//! The `settings.toml` and `ingame_face.toml` document texts: the headers,
//! `PlayerSettings::parse` and `to_toml`, the in-place `update_toml`
//! rewrite, `IngameFaceSettings::parse` and `to_toml`, and the appearance
//! table readers/emitters both share with `team_toml`.

use pes_version::PesVersion;
use toml_edit::{DocumentMut, Item, Value};

use super::keys::{self, STAR_TOP};
use super::{
    AppearanceSettings, IngameFaceSettings, KeyTable, Kind, NameSetting, PlayerSettings,
    SettingKey, SettingsError, get_appearance, held_on, set_appearance,
};

// The TOML half: `parse` reads a `settings.toml` text, `to_toml` emits the
// template (the spec's key-table block verbatim for a fully set settings),
// `update_toml` rewrites the `Some` values inside an existing document while
// preserving its comments and formatting.

/// The header of a generated `settings.toml`: the spec block's six comment
/// lines (the in-game face's sentence pointing at `ingame_face.toml`
/// included) and its four `name`/`shirt_name` comment lines, verbatim.
const HEADER: &str = "\
# settings.toml, inside a player folder. Every key is optional: an absent key takes its
# default (name and shirt_name: not written). A key line starting with \"#\" is unset and
# shows that default: delete the \"#\" to set it. Models are not chosen here: the player
# wears the models in this folder and in the shared folders its link files point at;
# boots_id/gloves_id only pick the game's stock models.
# The in-game face's keys (iris, face, hair) are in ingame_face.toml.

# name and shirt_name are written to the save only when the export's root holds the
# `write_names` marker; otherwise they are ignored and the names in the save stand.
# name: true = derive from the folder name (\"15 - Snuffy\" gives \"Snuffy\"; the whole
# folder name for players.txt-mapped folders); \"text\" = write as is; absent = not written.
";

/// The header of a generated `ingame_face.toml`: the spec block's five
/// comment lines, verbatim.
const INGAME_FACE_HEADER: &str = "\
# ingame_face.toml, inside a player folder: the in-game face, which the game draws when
# the folder holds no face model and no face link. The file marks the folder as wearing
# it. Every key is optional: an absent key takes its default, and an empty file is the
# game's default face. A key line starting with \"#\" is unset and shows that default:
# delete the \"#\" to set it.
";

/// The dotted path a settings value reports `key` under, naming the file the
/// key lives in: `ingame_face.toml`'s for a moved key (`iris_color`,
/// `face.facial_hair_type`, `hair.style`), `settings.toml`'s for the rest
/// ("appearance.strip.sleeves"; a top-level key is just its name).
pub(super) fn dotted(key: SettingKey) -> String {
    let spec = key.spec();
    if key.is_ingame_face() {
        leaf_path("", &spec)
    } else if spec.table == KeyTable::Top {
        spec.name.to_string()
    } else {
        format!("{}.{}", spec.table.path(), spec.name)
    }
}

/// The stored bound for `key` in `stored_ranges` (team TOML) mode: the
/// widest bit width the key's field is stored at across the version tables —
/// a `Player` source via `schema::widest_bit_width`, a `Face` source via the
/// ingame-face table. The stored value must fit it; the editor ranges the
/// strict mode enforces do not apply.
fn stored_bound(key: SettingKey) -> i64 {
    let width = match key.source() {
        keys::Source::Player(field) => crate::schema::widest_bit_width(field),
        keys::Source::Face(field) => crate::schema::ingame_face::INGAME_FACE_FIELDS
            .iter()
            .find(|spec| spec.field == field)
            .map(|spec| spec.bit_width)
            .expect("every face field is in the table"),
        // The angle + 1, 0 to 2: coded into `NoseType`, no width of its own.
        keys::Source::NoseAngle => return 2,
    };
    (1i64 << width) - 1
}

/// A key's TOML value for a stored `u8` (label string, signed physique
/// number, 1-based motion number, bool); `OutOfRange` for a value written
/// directly into a public field that the kind cannot represent. In
/// `stored_ranges` mode the bound is the field's stored width, and a
/// width-valid value with no label emits as the integer. `pub(crate)` for
/// `narrow_to`'s report, the aesthetics patch's refusal and the Team TOML's
/// capped-value notes.
pub(crate) fn toml_form(
    key: SettingKey,
    stored: u8,
    stored_ranges: bool,
) -> Result<Value, SettingsError> {
    let spec = &key.spec();
    if stored_ranges {
        let max = stored_bound(key);
        if i64::from(stored) > max {
            return Err(SettingsError::OutOfRange {
                key: dotted(key),
                value: i64::from(stored),
                range: format!("0 to {max}"),
            });
        }
    } else if !spec.kind.accepts_stored(stored) {
        return Err(SettingsError::OutOfRange {
            key: dotted(key),
            value: file_number(spec.kind, stored),
            range: range_text(spec.kind),
        });
    }
    Ok(match spec.kind {
        Kind::Number { .. }
        | Kind::Signed { .. }
        | Kind::OneBased { .. }
        | Kind::PlusOne { .. } => file_number(spec.kind, stored).into(),
        // Stored mode's width check lets through a preset id the editor
        // never writes; it has no TOML index, so it is refused here.
        Kind::Mapped(map) => match map.iter().position(|id| *id == stored) {
            Some(index) => i64::try_from(index).expect("a short map").into(),
            None => {
                return Err(SettingsError::OutOfRange {
                    key: dotted(key),
                    value: i64::from(stored),
                    range: range_text(spec.kind),
                });
            }
        },
        Kind::Bool => (stored != 0).into(),
        // Strict mode's accepts_stored bounds `stored` to a name; stored
        // mode falls back to the integer for a width-valid value with none.
        Kind::Labels { pairs, .. } => pairs
            .get(usize::from(stored))
            .map_or_else(|| i64::from(stored).into(), |(name, _)| (*name).into()),
    })
}

/// `stored` as a number under `kind`: in the file's units for a numeric
/// kind (shifted for a `Signed`, `OneBased` or `PlusOne` key, which the
/// emitter writes as this), the stored number for a `Mapped`, `Labels`
/// or `Bool` key, which a file writes as an index, a label or a bool.
/// An `OutOfRange` built from a stored value reports this beside
/// `range_text` (`SettingsError::OutOfRange::value`): a lip size stored
/// 15 reads as 8, outside -7 to 7.
pub(crate) fn file_number(kind: Kind, stored: u8) -> i64 {
    match kind {
        Kind::Signed { limit } => i64::from(stored) - i64::from(limit),
        Kind::OneBased { .. } => i64::from(stored) + 1,
        Kind::PlusOne { .. } => i64::from(stored) - 1,
        Kind::Number { .. } | Kind::Mapped(_) | Kind::Bool | Kind::Labels { .. } => {
            i64::from(stored)
        }
    }
}

/// The range text a `Kind` reports (`"0 to 7"`, `"-7 to 7"`, `"1 to 10"`,
/// `"-1 to 6"`, `"true, false"`, or the quoted label list). `pub(crate)` for the
/// aesthetics patch, whose `OutOfRange` and `UnknownLabel` carry the same
/// text.
pub(crate) fn range_text(kind: Kind) -> String {
    match kind {
        Kind::Number { min, max } => format!("{min} to {max}"),
        Kind::Signed { limit } => format!("-{limit} to {limit}"),
        Kind::OneBased { max } => format!("1 to {max}"),
        Kind::PlusOne { max } => format!("-1 to {max}"),
        Kind::Mapped(map) => format!("0 to {}", map.len() - 1),
        Kind::Bool => "true, false".to_string(),
        Kind::Labels { pairs, .. } => pairs
            .iter()
            .map(|(name, _)| format!("\"{name}\""))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

/// `body` padded so `#` starts at character 33 (1-based); a body longer than
/// the pad still gets one space before `#`. An empty comment leaves `body`
/// unpadded.
pub(crate) fn padded(body: &str, comment: &str) -> String {
    if comment.is_empty() {
        return body.to_string();
    }
    let pad = 32_usize.saturating_sub(body.len()).max(1);
    format!("{body}{}# {comment}", " ".repeat(pad))
}

/// `root` and `name` joined by a dot; `name` alone when the root is empty
/// (`ingame_face.toml`'s keys sit at the file's top level).
fn dotted_join(root: &str, name: &str) -> String {
    if root.is_empty() {
        name.to_string()
    } else {
        format!("{root}.{name}")
    }
}

/// The key's dotted path under `root` (`root` = the appearance table's own
/// path: "appearance" in settings.toml, "players.03.appearance" in team.toml,
/// "" in ingame_face.toml). A `Top` key sits outside that table, so the path
/// it gets here is no key's.
pub fn leaf_path(root: &str, spec: &keys::KeySpec) -> String {
    dotted_join(&absolute(root, spec.table), spec.name)
}

/// The item at a key's `(table, name)` inside the `appearance` table, `None`
/// when absent; `path` is the appearance table's dotted path for error keys;
/// a `Top` key never reaches it — its callers filter `Top` first.
fn lookup<'a>(
    appearance: &'a dyn toml_edit::TableLike,
    spec: &keys::KeySpec,
    path: &str,
) -> Result<Option<&'a Item>, SettingsError> {
    let table = match spec.table.sub_table() {
        None => appearance,
        Some(sub) => {
            let Some(item) = appearance.get(sub) else {
                return Ok(None);
            };
            match item.as_table_like() {
                Some(table) => table,
                None => {
                    return Err(SettingsError::WrongType {
                        key: dotted_join(path, sub),
                        expected: "a table",
                    });
                }
            }
        }
    };
    Ok(table.get(spec.name))
}

/// `star_rating`'s comment in a `settings.toml`, the one file whose rating the
/// Compiler may replace; the other documents take the key's own.
const SETTINGS_STAR_COMMENT: &str = "0 to 7 (PES 19 and later): how likely the player is to show up as the team's featured player in the pre-match screen. If he has fpc_on and none of his models shows the kit, the Compiler writes 0 instead; a minus sign (-7) keeps the number, only for special occasions";

/// The number a `settings.toml` writes for `star_rating`, its minus included;
/// `None` when it writes no number there.
fn written_star(document: &DocumentMut) -> Option<i64> {
    let spec = SettingKey::Star.spec();
    written(document, spec.table.path(), spec.name)?.as_integer()
}

/// The item `document` holds for the key `name` of the table at the dotted
/// path `table` ("" for the top level), `None` when it holds none.
fn written<'a>(document: &'a DocumentMut, table: &str, name: &str) -> Option<&'a Item> {
    table
        .split('.')
        .filter(|segment| !segment.is_empty())
        .chain([name])
        .try_fold(document.as_item(), |item, segment| item.get(segment))
}

/// Takes the `#` off the line that shows each key of `keys` commented out, as
/// the template lists an unset key (`# sleeves = "short"  # …`), so that a
/// value set there takes that line's place and keeps its range comment: the
/// key's first such line under its own table's header. The keys, each after
/// its table's dotted path, are ones the document does not hold.
fn uncomment(document: &mut DocumentMut, keys: &[(&str, &str)]) -> Result<(), SettingsError> {
    let mut left = keys.to_vec();
    let mut table = String::new();
    let mut text = String::new();
    for line in document.to_string().split_inclusive('\n') {
        if let Some((header, _)) = line.strip_prefix('[').and_then(|rest| rest.split_once(']')) {
            table = header.to_string();
        }
        let shown = line.strip_prefix('#').map(str::trim_start);
        let place = shown.and_then(line_key).and_then(|name| {
            left.iter()
                .position(|(of, key)| *of == table && *key == name)
        });
        match (shown, place) {
            (Some(shown), Some(place)) => {
                left.swap_remove(place);
                text.push_str(shown);
            }
            _ => text.push_str(line),
        }
    }
    *document = text
        .parse()
        .map_err(|e: toml_edit::TomlError| SettingsError::Toml(e.to_string()))?;
    Ok(())
}

/// The key that `line` sets, `None` when it is no line of TOML: a comment may
/// be a sentence that only starts as one.
fn line_key(line: &str) -> Option<String> {
    let document: DocumentMut = line.parse().ok()?;
    let (name, _) = document.iter().next()?;
    Some(name.to_string())
}

/// The stored `u8` behind one present item, range-checked per `kind`, its
/// key's own or, for a `settings.toml`'s `star_rating`, the signed one.
/// `stored_ranges` is `team_toml`'s mode: the editor range is documentation,
/// and any value the field's widest stored bit width can hold is accepted
/// (a real save's face types and celebration numbers go past the selectable
/// range, but not past the storage); a `Mapped` key still takes only its
/// list's places, in both modes. Any other number past the stored width
/// is refused with the value as written and the width in the file's units.
fn value(
    dotted: &str,
    key: SettingKey,
    kind: Kind,
    item: &Item,
    stored_ranges: bool,
) -> Result<u8, SettingsError> {
    // `value` is the file's number; the field stores `value + shift`, which
    // must fit the stored width. A refusal shifts the width the other way,
    // into the file's units.
    let wide = |value: i64, shift: i64| -> Result<u8, SettingsError> {
        let bound = stored_bound(key);
        let stored = value
            .checked_add(shift)
            .filter(|stored| (0..=bound).contains(stored))
            .ok_or_else(|| SettingsError::OutOfRange {
                key: dotted.to_string(),
                value,
                range: format!("{} to {}", -shift, bound - shift),
            })?;
        Ok(u8::try_from(stored).expect("bounded by the width check"))
    };
    let integer = |expected: &'static str| -> Result<i64, SettingsError> {
        item.as_value()
            .and_then(|v| v.as_integer())
            .ok_or_else(|| SettingsError::WrongType {
                key: dotted.to_string(),
                expected,
            })
    };
    match kind {
        Kind::Number { min, max } => {
            let value = integer("an integer")?;
            if stored_ranges {
                return wide(value, 0);
            }
            if !(i64::from(min)..=i64::from(max)).contains(&value) {
                return Err(SettingsError::OutOfRange {
                    key: dotted.to_string(),
                    value,
                    range: range_text(kind),
                });
            }
            Ok(u8::try_from(value).expect("the range check bounds it"))
        }
        Kind::Signed { limit } => {
            let limit = i64::from(limit);
            let value = integer("an integer")?;
            if stored_ranges {
                return wide(value, limit);
            }
            if !(-limit..=limit).contains(&value) {
                return Err(SettingsError::OutOfRange {
                    key: dotted.to_string(),
                    value,
                    range: range_text(kind),
                });
            }
            Ok(u8::try_from(value + limit).expect("in 0..=2 * limit"))
        }
        Kind::PlusOne { max } => {
            let value = integer("an integer")?;
            if stored_ranges {
                return wide(value, 1);
            }
            if !(-1..=i64::from(max)).contains(&value) {
                return Err(SettingsError::OutOfRange {
                    key: dotted.to_string(),
                    value,
                    range: range_text(kind),
                });
            }
            Ok(u8::try_from(value + 1).expect("in 0..=max + 1"))
        }
        // Both modes: only an index has a stored id to map to.
        Kind::Mapped(map) => {
            let value = integer("an integer")?;
            usize::try_from(value)
                .ok()
                .and_then(|index| map.get(index))
                .copied()
                .ok_or_else(|| SettingsError::OutOfRange {
                    key: dotted.to_string(),
                    value,
                    range: range_text(kind),
                })
        }
        Kind::OneBased { max } => {
            let value = integer("an integer")?;
            if stored_ranges {
                return wide(value, -1);
            }
            if !(1..=i64::from(max)).contains(&value) {
                return Err(SettingsError::OutOfRange {
                    key: dotted.to_string(),
                    value,
                    range: range_text(kind),
                });
            }
            Ok(u8::try_from(value - 1).expect("in 0..=max-1"))
        }
        Kind::Bool => item
            .as_value()
            .and_then(|v| v.as_bool())
            .map(u8::from)
            .ok_or_else(|| SettingsError::WrongType {
                key: dotted.to_string(),
                expected: "true or false",
            }),
        Kind::Labels { pairs, .. } => {
            if let Some(text) = item.as_value().and_then(|v| v.as_str()) {
                pairs
                    .iter()
                    .position(|(name, _)| *name == text)
                    .map(|index| u8::try_from(index).expect("labels fit u8"))
                    .ok_or_else(|| SettingsError::UnknownLabel {
                        key: dotted.to_string(),
                        label: text.to_string(),
                        allowed: range_text(kind),
                    })
            } else if stored_ranges {
                // Any width-valid integer is the stored value, inside the
                // list or past it: the emitter writes one past the list as
                // its integer, and an older file wrote every value so.
                let value = integer("a label string or an integer")?;
                wide(value, 0)
            } else {
                Err(SettingsError::WrongType {
                    key: dotted.to_string(),
                    expected: "a string",
                })
            }
        }
    }
}

/// The spec's table path under the appearance root `root` (`Appearance` →
/// `root`, `Physique` → `root.physique`; a top-level key's table is the root
/// itself, though its callers filter `Top` first).
fn absolute(root: &str, table: KeyTable) -> String {
    match table.sub_table() {
        None => root.to_string(),
        Some(sub) => dotted_join(root, sub),
    }
}

/// The first key at the top level of a `settings.toml` that is none of its
/// own is refused as `UnknownKey`. The keys inside `[appearance]` are not
/// looked at: [`parse_appearance`] has refused the unknown ones already.
fn reject_unknown(document: &DocumentMut) -> Result<(), SettingsError> {
    for (name, _) in document.iter() {
        match name {
            "name" | "shirt_name" | "appearance" => {}
            _ if SettingKey::ALL
                .iter()
                .any(|key| key.spec().table == KeyTable::Top && key.spec().name == name) => {}
            _ => {
                return Err(SettingsError::UnknownKey {
                    key: name.to_string(),
                });
            }
        }
    }
    Ok(())
}

/// Refuses the first leaf or table of the appearance table `item`, or of a
/// table under it, that no key held by `document` has: `UnknownKey`, or
/// `WrongType` for a value where a table belongs. `root` is the appearance
/// table's own dotted path, `sub` the name of the table under it being
/// walked (`None` for the appearance table itself).
///
/// Tables are compared by name, never by their dotted paths: this runs for
/// every key of every player, and a path built for each key of the table took
/// most of the time a whole cup's patch took to read.
fn reject_unknown_table(
    item: &Item,
    root: &str,
    sub: Option<&str>,
    document: AppearanceDocument,
) -> Result<(), SettingsError> {
    let path = sub.map_or_else(|| root.to_string(), |sub| dotted_join(root, sub));
    let Some(table) = item.as_table_like() else {
        return Err(SettingsError::WrongType {
            key: path,
            expected: "a table",
        });
    };
    for (leaf, inner) in table.iter() {
        let is_table = sub.is_none()
            && SettingKey::ALL
                .iter()
                .any(|key| key.spec().table.sub_table() == Some(leaf) && document.holds(*key));
        if is_table {
            reject_unknown_table(inner, root, Some(leaf), document)?;
        } else if !SettingKey::ALL.iter().any(|key| {
            let spec = key.spec();
            spec.name == leaf && spec.table.sub_table() == sub && document.holds(*key)
        }) {
            return Err(document.unheld_leaf(root, &path, leaf));
        }
    }
    Ok(())
}

/// A top-level model-ID key's parsed value: `None` when absent or `""`
/// (both mean default), `Some` for an integer inside the key's range. Any
/// other string is `WrongType`; a non-integer defers to the `Number` kind's
/// errors.
fn model_id(document: &DocumentMut, key: SettingKey) -> Result<Option<u8>, SettingsError> {
    let name = key.spec().name;
    let Some(item) = document.get(name) else {
        return Ok(None);
    };
    if let Some(text) = item.as_value().and_then(|v| v.as_str()) {
        return if text.is_empty() {
            Ok(None)
        } else {
            Err(SettingsError::WrongType {
                key: name.to_string(),
                expected: "an integer or \"\"",
            })
        };
    }
    value(name, key, key.spec().kind, item, false).map(Some)
}

/// Which document an appearance table is parsed from or emitted into:
/// `settings.toml`'s `[appearance]`, Team TOML's `[players.NN.appearance]`,
/// the aesthetics patch's `[teams.players.NN.appearance]`, or
/// `ingame_face.toml` (the in-game face's keys alone, at the top level).
/// The document settles the value bounds, which keys the walks visit and
/// whether the range comments and commented defaults emit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AppearanceDocument {
    /// `settings.toml`: the editor ranges the key comments document apply,
    /// `star_rating` taking a minus too (`PlayerSettings::star_rating_kept`).
    /// The in-game face's keys are `ingame_face.toml`'s: one left here is
    /// an unknown key.
    Settings,
    /// Team TOML's `[players.NN.appearance]`: bounds are each field's
    /// widest stored bit width (a real save's values go past the editor
    /// ranges), a `Mapped` key's list excepted.
    Team,
    /// A patch's `[teams.players.NN.appearance]`: the joined schema (every
    /// non-top key, as Team TOML) narrowed to the keys `version` holds —
    /// the patch's compiler-resolved look, so the editor ranges apply and
    /// a schema key the version lacks is `NotInThisVersion`, not a stray
    /// one. Emitted with no key comments and no commented defaults: a
    /// patch's look is whole or absent.
    Patch(PesVersion),
    /// `ingame_face.toml`: `iris_color` at the top level, `[face]` and
    /// `[hair]` — the `[appearance]` face run with the root dropped. The
    /// editor ranges apply, as `settings.toml`'s.
    IngameFace,
}

impl AppearanceDocument {
    /// Team TOML's range mode: bounds are the field's widest stored bit
    /// width, not the editor ranges the export files' key comments give
    /// (a `Mapped` key still takes only its list's places).
    fn stored_ranges(self) -> bool {
        matches!(self, Self::Team)
    }

    /// Whether the document emits the keys' range comments and a commented
    /// line for an absent key (`None`): the author-facing documents do, a
    /// generated patch does not.
    fn comments(self) -> bool {
        !matches!(self, Self::Patch(_))
    }

    /// Whether the document holds `key`: `settings.toml` every non-top key
    /// but the in-game face's (which `ingame_face.toml` holds), Team TOML
    /// every non-top key, a patch every non-top key its version stores,
    /// `ingame_face.toml` the in-game face's alone.
    fn holds(self, key: SettingKey) -> bool {
        match self {
            Self::Settings => key.spec().table != KeyTable::Top && !key.is_ingame_face(),
            Self::Team => key.spec().table != KeyTable::Top,
            Self::Patch(version) => key.spec().table != KeyTable::Top && held_on(key, version),
            Self::IngameFace => key.is_ingame_face(),
        }
    }

    /// The error for a leaf the document does not hold: a schema key a
    /// patch's version does not store is `NotInThisVersion` (the compiler
    /// wrote it for another version), everything else `UnknownKey` at the
    /// leaf's dotted path.
    fn unheld_leaf(&self, root: &str, path: &str, leaf: &str) -> SettingsError {
        let key = dotted_join(path, leaf);
        if let Self::Patch(version) = self
            && SettingKey::ALL.iter().any(|other| {
                other.spec().table != KeyTable::Top
                    && absolute(root, other.spec().table) == path
                    && other.spec().name == leaf
                    && !held_on(*other, *version)
            })
        {
            return SettingsError::NotInThisVersion { key };
        }
        SettingsError::UnknownKey { key }
    }
}

/// The `[appearance]` table at `item` (dotted path `path`: "appearance" in a
/// settings.toml, "players.03.appearance" in a team.toml, "" for an
/// ingame_face.toml, whose whole document is the table) parsed into stored
/// values. Shared with `team_toml` so the nested key handling has one home.
pub(crate) fn parse_appearance(
    item: &Item,
    path: &str,
    document: AppearanceDocument,
) -> Result<AppearanceSettings, SettingsError> {
    let Some(appearance) = item.as_table_like() else {
        return Err(SettingsError::WrongType {
            key: path.to_string(),
            expected: "a table",
        });
    };
    let mut out = AppearanceSettings::default();
    for key in SettingKey::ALL {
        let spec = key.spec();
        if !document.holds(key) {
            continue; // a key the document does not hold
        }
        let Some(item) = lookup(appearance, &spec, path)? else {
            continue;
        };
        let leaf = leaf_path(path, &spec);
        let stored = if key == SettingKey::Star && document == AppearanceDocument::Settings {
            // The number alone: `PlayerSettings::parse` reads the minus itself.
            let signed = Kind::Signed { limit: STAR_TOP };
            value(&leaf, key, signed, item, false)?.abs_diff(STAR_TOP)
        } else {
            value(&leaf, key, spec.kind, item, document.stored_ranges())?
        };
        set_appearance(&mut out, key, Some(stored));
    }
    reject_unknown_table(item, path, None, document)?;
    Ok(out)
}

/// The `[prefix]` table plus its subtables appended to `out`, in key
/// order: a `Some` emits its line with the key's comment, a `None` the
/// commented line at the key's default. Shared with `team_toml`'s
/// `[players.NN.appearance]` (`AppearanceDocument::Team`) and the
/// aesthetics patch's `[teams.players.NN.appearance]`
/// (`AppearanceDocument::Patch`), where only the held keys emit, with no
/// comments: a `None` has no line at all. `star_rating_kept` writes the star
/// rating's minus, which only a `settings.toml` may hold.
pub(crate) fn emit_appearance(
    out: &mut String,
    prefix: &str,
    appearance: &AppearanceSettings,
    document: AppearanceDocument,
    star_rating_kept: bool,
) -> Result<(), SettingsError> {
    let mut table = KeyTable::Top;
    for key in SettingKey::ALL {
        let spec = key.spec();
        if !document.holds(key) {
            continue; // a key the document does not hold
        }
        if spec.table != table {
            let table_path = absolute(prefix, spec.table);
            // The document's own root table has no header line: its keys
            // (`ingame_face.toml`'s `iris_color`) sit at the top level.
            if !table_path.is_empty() {
                // Team TOML's key comments give the editor ranges while its
                // import accepts the stored ones: the header carries that.
                let comment = if document.stored_ranges() && spec.table == KeyTable::Appearance {
                    "the comments give the game's editor range; an import accepts the stored \
                     range"
                } else {
                    ""
                };
                out.push_str(&format!(
                    "\n{}\n",
                    padded(&format!("[{table_path}]"), comment)
                ));
            }
            table = spec.table;
        }
        let stored = get_appearance(appearance, key);
        // A patch's look is whole or absent: a `None` has no line to write.
        if stored.is_none() && !document.comments() {
            continue;
        }
        let body = match stored {
            Some(stored) => {
                let mut value = toml_form(key, stored, document.stored_ranges())?;
                if star_rating_kept && key == SettingKey::Star {
                    value = (-i64::from(stored)).into();
                }
                format!("{} = {value}", spec.name)
            }
            None => {
                let default = spec.default.expect("a non-Top key carries a default");
                format!(
                    "{} = {}",
                    spec.name,
                    toml_form(key, default, document.stored_ranges())?
                )
            }
        };
        let comment = if !document.comments() {
            ""
        } else if key == SettingKey::Star && document == AppearanceDocument::Settings {
            SETTINGS_STAR_COMMENT
        } else {
            spec.comment
        };
        let line = padded(&body, comment);
        match stored {
            Some(_) => out.push_str(&line),
            None => out.push_str(&format!("# {line}")),
        }
        out.push('\n');
    }
    Ok(())
}

impl PlayerSettings {
    /// Reads a `settings.toml` text. Every key is optional; anything the key
    /// table does not know (a stray table, or an in-game face key — they are
    /// `ingame_face.toml`'s) is `UnknownKey`. A minus before `star_rating` is
    /// read into `star_rating_kept`. The first error met, in
    /// `SettingKey::ALL` order then the unknown-key sweep, is the one
    /// reported.
    pub fn parse(text: &str) -> Result<Self, SettingsError> {
        let document: DocumentMut = text
            .parse()
            .map_err(|e: toml_edit::TomlError| SettingsError::Toml(e.to_string()))?;
        let mut settings = PlayerSettings::default();
        if let Some(item) = document.get("name") {
            settings.name = Some(match item.as_value() {
                Some(Value::Boolean(b)) if *b.value() => NameSetting::FromFolder,
                Some(Value::String(s)) if s.value().contains('\0') => {
                    return Err(SettingsError::WrongType {
                        key: "name".to_string(),
                        expected: "a string without NUL",
                    });
                }
                Some(Value::String(s)) => NameSetting::Explicit(s.value().clone()),
                _ => {
                    return Err(SettingsError::WrongType {
                        key: "name".to_string(),
                        expected: "true or a string",
                    });
                }
            });
        }
        if let Some(item) = document.get("shirt_name") {
            settings.shirt_name = Some(match item.as_value() {
                Some(Value::String(s)) if s.value().contains('\0') => {
                    return Err(SettingsError::WrongType {
                        key: "shirt_name".to_string(),
                        expected: "a string without NUL",
                    });
                }
                Some(Value::String(s)) => s.value().clone(),
                _ => {
                    return Err(SettingsError::WrongType {
                        key: "shirt_name".to_string(),
                        expected: "a string",
                    });
                }
            });
        }
        settings.boots_id = model_id(&document, SettingKey::BootsId)?;
        settings.gloves_id = model_id(&document, SettingKey::GlovesId)?;
        if let Some(item) = document.get("appearance") {
            settings.appearance =
                parse_appearance(item, "appearance", AppearanceDocument::Settings)?;
            settings.star_rating_kept = Self::keeps_star_rating(&document);
        }
        reject_unknown(&document)?;
        Ok(settings)
    }

    /// The template `settings.toml`: the spec block verbatim for a settings
    /// where every key the file holds is `Some`; an unset key is its line commented out at
    /// the key's default (`KeySpec::default`). `OutOfRange` for a value
    /// written directly into a public field that the key's kind cannot
    /// represent.
    pub fn to_toml(&self) -> Result<String, SettingsError> {
        let mut out = HEADER.to_string();
        match &self.name {
            Some(NameSetting::FromFolder) => out.push_str("name = true\n"),
            Some(NameSetting::Explicit(name)) => {
                out.push_str(&format!("name = {}\n", Value::from(name.as_str())));
            }
            None => out.push_str("# name = true\n"),
        }
        let shirt_name = padded(
            &format!(
                "shirt_name = {}",
                Value::from(self.shirt_name.as_deref().unwrap_or(""))
            ),
            "\"text\" = write as is; absent = not written",
        );
        match &self.shirt_name {
            Some(_) => out.push_str(&format!("{shirt_name}\n")),
            None => out.push_str(&format!("# {shirt_name}\n")),
        }
        // The stock-model IDs are uncommented in every case: `""` is what a
        // template shows for default (TOML has no bare `key =`).
        for (key, id) in [
            (SettingKey::BootsId, self.boots_id),
            (SettingKey::GlovesId, self.gloves_id),
        ] {
            let spec = key.spec();
            let body = match id {
                Some(id) => format!("{} = {}", spec.name, toml_form(key, id, false)?),
                None => format!("{} = \"\"", spec.name),
            };
            out.push_str(&padded(&body, spec.comment));
            out.push('\n');
        }
        emit_appearance(
            &mut out,
            "appearance",
            &self.appearance,
            AppearanceDocument::Settings,
            self.star_rating_kept,
        )?;
        Ok(out)
    }

    /// Rewrites the `Some` values of an existing document, preserving its
    /// comments and formatting; `None` keys are left as the user wrote them
    /// (a commented key stays commented). A key that the document shows only
    /// commented out is set on that line, which keeps its range comment.
    /// Missing tables are created as standard tables; no comments are added.
    /// `star_rating` gets a minus with `star_rating_kept`. Without it, which
    /// settings read from a save never have, a number that is already the one
    /// to write keeps the minus it has there, and another is written without
    /// one. A table position (`appearance` or one of its subtables)
    /// holding a non-table item is `WrongType`. An in-game face key is never
    /// written: `ingame_face.toml` holds them.
    pub fn update_toml(&self, document: &mut DocumentMut) -> Result<(), SettingsError> {
        let mut values: Vec<(KeyTable, &str, Value)> = Vec::new();
        match &self.name {
            Some(NameSetting::FromFolder) => values.push((KeyTable::Top, "name", true.into())),
            Some(NameSetting::Explicit(name)) => {
                values.push((KeyTable::Top, "name", name.as_str().into()));
            }
            None => {}
        }
        if let Some(shirt_name) = &self.shirt_name {
            values.push((KeyTable::Top, "shirt_name", shirt_name.as_str().into()));
        }
        for (key, id) in [
            (SettingKey::BootsId, self.boots_id),
            (SettingKey::GlovesId, self.gloves_id),
        ] {
            if let Some(id) = id {
                values.push((KeyTable::Top, key.spec().name, toml_form(key, id, false)?));
            }
        }
        for key in SettingKey::ALL {
            let spec = key.spec();
            if spec.table == KeyTable::Top || key.is_ingame_face() {
                continue; // top-level keys were taken above; the in-game face's are `ingame_face.toml`'s
            }
            let Some(stored) = self.get(key) else {
                continue;
            };
            let mut value = toml_form(key, stored, false)?;
            if key == SettingKey::Star {
                if self.star_rating_kept {
                    value = (-i64::from(stored)).into();
                } else if written_star(document)
                    .is_some_and(|written| written.unsigned_abs() == u64::from(stored))
                {
                    continue;
                }
            }
            values.push((spec.table, spec.name, value));
        }
        set_values(document, "appearance", values)
    }

    /// Whether the `settings.toml` text in `document` writes `star_rating`
    /// with a minus: the `star_rating_kept` that `parse` reads, for a caller
    /// that updates the text without parsing it.
    pub fn keeps_star_rating(document: &DocumentMut) -> bool {
        written_star(document).is_some_and(|star| star < 0)
    }
}

impl IngameFaceSettings {
    /// Reads an `ingame_face.toml` text: `iris_color` at the top level,
    /// `[face]` and `[hair]` — the key table's in-game face keys at their
    /// `[appearance]` paths with the root dropped, each taking its widest range
    /// over the versions, as `settings.toml`'s keys do. Every key
    /// is optional, an empty text the default face; anything the document
    /// does not hold is `UnknownKey` with its path.
    pub fn parse(text: &str) -> Result<Self, SettingsError> {
        let document: DocumentMut = text
            .parse()
            .map_err(|e: toml_edit::TomlError| SettingsError::Toml(e.to_string()))?;
        let appearance = parse_appearance(document.as_item(), "", AppearanceDocument::IngameFace)?;
        Ok(Self {
            iris_color: appearance.iris_color,
            face: appearance.face,
            hair: appearance.hair,
        })
    }

    /// The template `ingame_face.toml`: the header, then the `iris_color`
    /// line and the `[face]` and `[hair]` tables — the key table's lines
    /// with the `[appearance]` root dropped. An unset key is its line
    /// commented out at the key's default (`KeySpec::default`). `OutOfRange`
    /// for a value written directly into a public field that the key's kind
    /// cannot represent.
    pub fn to_toml(&self) -> Result<String, SettingsError> {
        let mut out = INGAME_FACE_HEADER.to_string();
        out.push('\n');
        emit_appearance(
            &mut out,
            "",
            &self.appearance(),
            AppearanceDocument::IngameFace,
            false,
        )?;
        Ok(out)
    }

    /// Rewrites the `Some` values of an existing `ingame_face.toml` in place,
    /// as `PlayerSettings::update_toml` does those of a `settings.toml`.
    pub fn update_toml(&self, document: &mut DocumentMut) -> Result<(), SettingsError> {
        let appearance = self.appearance();
        let mut values = Vec::new();
        for key in SettingKey::ALL {
            if let Some(stored) = get_appearance(&appearance, key) {
                let spec = key.spec();
                values.push((spec.table, spec.name, toml_form(key, stored, false)?));
            }
        }
        set_values(document, "", values)
    }

    /// An appearance table with the face's keys alone, in the form that
    /// `get_appearance` reads.
    fn appearance(&self) -> AppearanceSettings {
        AppearanceSettings {
            iris_color: self.iris_color,
            face: self.face.clone(),
            hair: self.hair.clone(),
            ..AppearanceSettings::default()
        }
    }
}

/// Sets each of `values`, a key's table, its name and its value, in
/// `document`, whose appearance table is at the dotted path `root`
/// ("appearance" in a `settings.toml`, "" in an `ingame_face.toml`). A value
/// takes the place of the one there or of the key's commented line, whose
/// comments stay; a table the document lacks is created at its end.
fn set_values(
    document: &mut DocumentMut,
    root: &str,
    values: Vec<(KeyTable, &str, Value)>,
) -> Result<(), SettingsError> {
    let values: Vec<(String, &str, Value)> = values
        .into_iter()
        .map(|(table, name, value)| {
            let path = if table == KeyTable::Top {
                String::new()
            } else {
                absolute(root, table)
            };
            (path, name, value)
        })
        .collect();
    let unset: Vec<(&str, &str)> = values
        .iter()
        .filter(|(table, name, _)| written(document, table, name).is_none())
        .map(|(table, name, _)| (table.as_str(), *name))
        .collect();
    uncomment(document, &unset)?;
    // The comments that end the document belong to its last table, the unset keys of that one among
    // them. The document would write them after a table created here, so they go before it.
    let mut ending = document.trailing().as_str().unwrap_or_default().to_owned();
    if ending.trim().is_empty() {
        ending.clear();
    } else {
        document.set_trailing("");
    }
    for (table, name, value) in values {
        let table = if table.is_empty() {
            document.as_item_mut()
        } else {
            table_at(document, &table, &mut ending)?
        };
        let item = &mut table[name];
        let decor = item.as_value().map(|old| old.decor().clone());
        *item = Item::Value(value);
        if let (Some(decor), Item::Value(new)) = (decor, item) {
            *new.decor_mut() = decor;
        }
    }
    if !ending.is_empty() {
        document.set_trailing(ending);
    }
    Ok(())
}

/// The table item at `table_path` ("appearance.strip"), created as a
/// standard table where the document lacks it, after the comments in `ending`,
/// which it then empties; a position holding a non-table is `WrongType` naming
/// the walked path.
fn table_at<'a>(
    document: &'a mut DocumentMut,
    table_path: &str,
    ending: &mut String,
) -> Result<&'a mut Item, SettingsError> {
    let mut item = document.as_item_mut();
    let mut path = String::new();
    for segment in table_path.split('.') {
        if !path.is_empty() {
            path.push('.');
        }
        path.push_str(segment);
        let child = match item {
            Item::Table(table) => {
                if !table.contains_key(segment) {
                    let mut created = toml_edit::Table::new();
                    if !ending.is_empty() {
                        let comments = std::mem::take(ending);
                        let prefix = format!("{}\n\n", comments.trim_end());
                        created.decor_mut().set_prefix(prefix);
                    }
                    table.insert(segment, Item::Table(created));
                }
                table.get_mut(segment).expect("just inserted")
            }
            Item::Value(Value::InlineTable(_)) => {
                let child = &mut item[segment];
                if matches!(child, Item::None) {
                    *child = Item::Value(Value::InlineTable(toml_edit::InlineTable::new()));
                }
                child
            }
            _ => {
                return Err(SettingsError::WrongType {
                    key: path,
                    expected: "a table",
                });
            }
        };
        match child {
            Item::Table(_) | Item::Value(Value::InlineTable(_)) => item = child,
            _ => {
                return Err(SettingsError::WrongType {
                    key: path,
                    expected: "a table",
                });
            }
        }
    }
    Ok(item)
}
