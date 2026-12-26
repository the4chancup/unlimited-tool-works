//! The `Kit Configs/` and `Kit Textures/` folders moved into `Kits/`
//! (spec/export_upgrader.md "Restructures kits"):
//!
//! - every config becomes its kit folder's `config.toml`, its undecoded bits
//!   kept in the `[unknown]` table. Its texture-name fields are dropped: the
//!   compiler re-derives them from the textures present;
//! - every kit texture lands in its kit's folder under the generic `kit` name;
//! - the Note's kit entries give each kit its `colors.txt` and icon;
//! - a field naming another texture gives the kit a copy of it, since the
//!   compiler derives each field from its own stem's file and the field
//!   would otherwise compile blank;
//! - a texture every kit shares moves to `Kits/all/`.
//!
//! What never reached the game lands in `leftovers` and is reported
//! `leftover_dropped`, the run clean; a file the step takes but cannot
//! place is consumed and reported `unmigrated_content` with its reason.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use aesthetics_export::read_colors_txt;
use kit_config::{KitConfig, KitSlot};
use pes_version::PesVersion;
use studio_core::{Disposition, Message, Scope};

use crate::messages::{Code, INPUT, UnmigratedReason, read_failed, tool_message, unmigrated};
use crate::note;
use crate::players::{file_name, path_scope};
use crate::source::SourceFailure;

/// What step 5 makes of an export's `Kit Configs/` and `Kit Textures/`: the
/// files written into `Kits/`, the input files they account for, and the
/// findings on the input.
#[derive(Debug, Default)]
pub(crate) struct KitFolders {
    /// Generated files: output path (`Kits/p1/config.toml`) and contents.
    pub(crate) written: Vec<(String, Vec<u8>)>,
    /// Input path → output path, copied as they are.
    pub(crate) copies: Vec<(String, String)>,
    /// Input path → output path for each file written from that one input:
    /// a decoded config's `config.toml`, a converted `.ftex`'s `.dds`. The
    /// Note's colors and icons are not here; the kit cell names the Note.
    pub(crate) converted: Vec<(String, String)>,
    /// Input path → the output its copy held in its own kit folder before
    /// the hoist put one copy in `Kits/all/` and dropped the others, one
    /// pair per kit per hoisted stem, the first kit's included: the hoist
    /// rewrote the copies a kit cell's From reads, so the cell lists these
    /// inputs by this record.
    pub(crate) hoisted: Vec<(String, String)>,
    /// Input files accounted for; the run's fallback reports every other one.
    pub(crate) consumed: BTreeSet<String>,
    /// Input files the step recognized as leftovers (step 10): the run's
    /// fallback reports each `leftover_dropped`, the run clean, rather than
    /// `unmigrated_content`. A file here is not in `consumed`.
    pub(crate) leftovers: BTreeSet<String>,
    /// Findings on the input, in input-path order, a file's own findings in
    /// the order met.
    pub(crate) findings: Vec<Message>,
}

/// The `<suffix>` a config name's `???_DEF_<suffix>_realUni.bin` shape
/// carries — any three characters, `_DEF_`, the suffix and `_realUni.bin`,
/// the fixed parts in any letter case.
fn config_suffix(file_name: &str) -> Option<&str> {
    let body = file_name
        .char_indices()
        .nth(3)
        .map(|(index, _)| &file_name[index..])?;
    if !body.get(..5)?.eq_ignore_ascii_case("_DEF_") {
        return None;
    }
    let tail = &body[5..];
    let suffix_len = tail.len().checked_sub(12)?;
    if !tail.get(suffix_len..)?.eq_ignore_ascii_case("_realUni.bin") {
        return None;
    }
    tail.get(..suffix_len)
}

/// The slot a kit config's file name carries: `config_suffix`'s shape, the
/// suffix a kit-config entry suffix (`1st` … `9th`, `GK1st`).
pub(crate) fn config_slot(file_name: &str) -> Option<KitSlot> {
    KitSlot::from_config_suffix(config_suffix(file_name)?)
}

/// Whether `file_name` is a config name for a goalkeeper past the first —
/// `???_DEF_GK2nd_realUni.bin` … `GK9th`, in any letter case: a second or
/// later goalkeeper kit has no Studio slot and is a leftover (step 10).
fn gk_config_beyond_first(file_name: &str) -> bool {
    let Some(suffix) = config_suffix(file_name) else {
        return false;
    };
    suffix
        .get(..2)
        .is_some_and(|head| head.eq_ignore_ascii_case("GK"))
        && suffix.get(2..).is_some_and(|ordinal| {
            ["2nd", "3rd", "4th", "5th", "6th", "7th", "8th", "9th"]
                .iter()
                .any(|known| ordinal.eq_ignore_ascii_case(known))
        })
}

/// The slot a kit texture's file name carries, its output name's tail and
/// whether it is an FTEX to convert: `u`, any four characters, the slot's
/// two characters (`p1` … `p9`, `g1`), the rest of the stem (empty or
/// starting with `_`), then `.dds` or `.ftex` — the fixed parts in any
/// letter case. The rest is returned with the extension as written for a
/// `.dds`, rewritten `.dds` for an `.ftex` (`_back.dds`, `.dds`), so the
/// output name is `kit` + it.
pub(crate) fn texture_slot(file_name: &str) -> Option<(KitSlot, Cow<'_, str>, bool)> {
    let (stem, extension) = file_name.rsplit_once('.')?;
    let ftex = if extension.eq_ignore_ascii_case("dds") {
        false
    } else if extension.eq_ignore_ascii_case("ftex") {
        true
    } else {
        return None;
    };
    if !stem.get(..1)?.eq_ignore_ascii_case("u") {
        return None;
    }
    let slot_at = stem.char_indices().nth(5).map(|(index, _)| index)?;
    let slot = KitSlot::parse(stem.get(slot_at..slot_at + 2)?)?;
    let rest_of_stem = &stem[slot_at + 2..];
    if !rest_of_stem.is_empty() && !rest_of_stem.starts_with('_') {
        return None;
    }
    let tail = if ftex {
        Cow::Owned(format!("{rest_of_stem}.dds"))
    } else {
        Cow::Borrowed(&file_name[slot_at + 2..])
    };
    Some((slot, tail, ftex))
}

/// What a Note kit entry's colors give its kit: the two colors as the Note
/// spells them and the icon marker number.
struct KitEntry {
    /// The two colors, each as the Note spells it.
    colors: [String; 2],
    /// The `icon_<N>` number; `None` for none or the default 3.
    icon: Option<u8>,
}

/// A kit entry's colors (step 5): split at each `-`, the parts trimmed. Two
/// or three parts read; one, or four and more, do not. The first two are each
/// one color by the `colors.txt` grammar; either failing, the entry does not
/// read. A third part that parses as a whole number from 0 to 23 other than
/// 3 (the default) is the icon; any other third part gives none.
fn kit_entry(colors: &str) -> Option<KitEntry> {
    let parts: Vec<&str> = colors.split('-').map(str::trim).collect();
    let (first, second, third) = match parts.as_slice() {
        [first, second] => (*first, *second, None),
        [first, second, third] => (*first, *second, Some(*third)),
        _ => return None,
    };
    let one_color = |part: &str| {
        let read = read_colors_txt(part.as_bytes(), 1);
        (read.colors.len() == 1 && read.refused.is_empty()).then(|| part.to_owned())
    };
    let icon = third
        .and_then(|part| part.parse::<u8>().ok())
        .filter(|number| *number != 3 && *number <= 23);
    Some(KitEntry {
        colors: [one_color(first)?, one_color(second)?],
        icon,
    })
}

/// What a config's texture-name field names (step 5): its bytes up to the
/// first NUL, then by position `u`/`U`, any four characters, the slot
/// (`p0` in any case is the config's own), then the rest (`_back`,
/// `_front`, …). Anything else names nothing.
fn field_texture(field: &[u8; 16], own_slot: KitSlot) -> Option<(KitSlot, &str)> {
    let end = field.iter().position(|byte| *byte == 0).unwrap_or(16);
    let text = std::str::from_utf8(&field[..end]).ok()?;
    if !text.get(..1)?.eq_ignore_ascii_case("u") {
        return None;
    }
    let slot_at = text.char_indices().nth(5).map(|(index, _)| index)?;
    let slot_text = text.get(slot_at..slot_at + 2)?;
    let slot = if slot_text.eq_ignore_ascii_case("p0") {
        own_slot
    } else {
        KitSlot::parse(slot_text)?
    };
    Some((slot, &text[slot_at + 2..]))
}

/// The folded stem of an output path's file name (`kit_back.dds` →
/// `kit_back`, `kit_Back.DDS` the same): the name two files share or not.
fn folded_stem(output: &str) -> String {
    let name = output.rsplit('/').next().unwrap_or(output);
    let stem = name.rsplit_once('.').map(|(stem, _)| stem).unwrap_or(name);
    vtree::fold_name(stem)
}

/// The kit folder a decoded config became: its input file, its bytes (the
/// one-config compare) and its five texture-name fields, kept for the copy
/// pass after `config.toml` drops them.
struct Decided<'a> {
    /// The `Kit Configs` file it came from.
    path: &'a String,
    /// Its raw bytes.
    bytes: Vec<u8>,
    /// `source_texture_names` as decoded.
    fields: [[u8; 16]; 5],
}

/// What step 5 makes of `files`' `Kit Configs/` and `Kit Textures/` and the
/// Note's kit entries (`note` the Note's path and text, `None` without one;
/// `full` whether the output is a Full export, which gains an empty `p1`
/// for the `all/` hoist when no player kit is written and an empty `g1`
/// when no `g1` is): every config decoded and converted to its kit folder's
/// `config.toml`, every texture a kit folder takes copied or converted
/// under the generic `kit` name — a `Midcup` export's texture of a slot no
/// config or entry gives migrates too — each kit entry's colors and icon
/// written beside it, then the copy and the hoist.
#[expect(clippy::too_many_lines, reason = "older than the 200-line limit")]
pub(crate) fn kit_folders(
    files: &[String],
    version: PesVersion,
    note: Option<(&str, &str)>,
    full: bool,
    mut read: impl FnMut(&str) -> Result<Vec<u8>, SourceFailure>,
) -> KitFolders {
    let mut folders = KitFolders::default();
    let mut failures: BTreeMap<String, Vec<Message>> = BTreeMap::new();

    // The `Kit Configs` candidates, a file directly in the folder or in one
    // subfolder of it whose name reads (a deeper file or another name is a
    // leftover or unmigrated content below), roots first then the subfolder
    // level. `files` is sorted, so each group holds its paths in order.
    let mut roots = Vec::new();
    let mut below = Vec::new();
    for file in files {
        let Some((top, rest)) = file.split_once('/') else {
            continue;
        };
        if !top.eq_ignore_ascii_case("kit configs") {
            continue;
        }
        let name = file_name(file);
        // Step 10's stray rule, wherever the file sits: what `classify`
        // reads as no known kind and is no `.txt` note never reached the
        // game.
        if crate::players::is_stray(name, None) {
            folders.leftovers.insert(file.clone());
            continue;
        }
        let Some(slot) = config_slot(name) else {
            // A config for a goalkeeper past the first is a leftover
            // (step 10); every other name `config_slot` refuses is
            // unmigrated content, reported here and consumed.
            if gk_config_beyond_first(name) {
                folders.leftovers.insert(file.clone());
            } else {
                failures.entry(file.clone()).or_default().push(unmigrated(
                    Scope::File {
                        export_id: INPUT,
                        path: path_scope(file),
                    },
                    Disposition::DropFile,
                    UnmigratedReason::ConfigNameInvalid,
                    None,
                    vec![],
                ));
                folders.consumed.insert(file.clone());
            }
            continue;
        };
        match rest.matches('/').count() {
            0 => roots.push((file, slot)),
            1 => below.push((file, slot)),
            // Deeper than the one subfolder the old layout flattened.
            _ => {
                failures.entry(file.clone()).or_default().push(unmigrated(
                    Scope::File {
                        export_id: INPUT,
                        path: path_scope(file),
                    },
                    Disposition::DropFile,
                    UnmigratedReason::ConfigTooDeep,
                    None,
                    vec![],
                ));
                folders.consumed.insert(file.clone());
            }
        }
    }

    // A slot's config is its first candidate that reads and decodes — decided
    // before any byte compares, so a config that fails leaves the slot to the
    // next one; a later file of the slot is one config when its bytes match
    // the kit's, and unmigrated content otherwise.
    let mut decided: BTreeMap<KitSlot, Decided> = BTreeMap::new();
    for (file, slot) in roots.iter().chain(&below) {
        match read(file) {
            Err(failure) => {
                failures
                    .entry(file.as_str().to_owned())
                    .or_default()
                    .push(read_failed(INPUT, failure, Disposition::DropFile));
                folders.consumed.insert((*file).clone());
            }
            Ok(bytes) => match decided.get(slot) {
                Some(kept) if kept.bytes == bytes => {
                    folders.consumed.insert((*file).clone());
                }
                // A second config of the slot, its bytes different:
                // unmigrated, `other` the config that became the kit's.
                Some(kept) => {
                    failures
                        .entry((*file).clone())
                        .or_default()
                        .push(unmigrated(
                            Scope::File {
                                export_id: INPUT,
                                path: path_scope(file),
                            },
                            Disposition::DropFile,
                            UnmigratedReason::ConfigTaken,
                            Some(kept.path.clone()),
                            vec![],
                        ));
                    folders.consumed.insert((*file).clone());
                }
                None => match KitConfig::decode(&bytes, version) {
                    Ok(mut config) => {
                        let fields = config
                            .source_texture_names
                            .expect("a decoded config carries its five texture-name fields");
                        config.source_texture_names = None;
                        let output = format!("Kits/{}/config.toml", slot.as_str());
                        folders
                            .written
                            .push((output.clone(), config.to_toml().into_bytes()));
                        folders.converted.push(((*file).clone(), output));
                        decided.insert(
                            *slot,
                            Decided {
                                path: file,
                                bytes,
                                fields,
                            },
                        );
                        folders.consumed.insert((*file).clone());
                    }
                    Err(error) => {
                        failures
                            .entry(file.as_str().to_owned())
                            .or_default()
                            .push(unmigrated(
                                Scope::File {
                                    export_id: INPUT,
                                    path: path_scope(file),
                                },
                                Disposition::DropFile,
                                UnmigratedReason::ConfigUndecodable,
                                None,
                                vec![("error", error.to_string())],
                            ));
                        folders.consumed.insert((*file).clone());
                    }
                },
            },
        }
    }

    // The Note's kit entries (step 5): `gk:` in any letter case is the
    // goalkeeper's, the first giving g1; the others give p1 … p9 in Note
    // order. A second `gk:` entry has no slot and is a leftover (step 10:
    // no version the cup plays shows a second goalkeeper kit); a player
    // entry past the ninth has none either and stays unmigrated content,
    // and so is an entry whose colors do not read — its slot still counts
    // as given, so the later entries keep theirs: dropping it would shift
    // every kit after it down a slot, onto another kit's config.
    let mut entry_slots: Vec<KitSlot> = Vec::new();
    if let Some((note_path, note_text)) = note {
        let mut players_taken = 0usize;
        let mut gk_taken = false;
        const PLAYER_SLOTS: [KitSlot; 9] = [
            KitSlot::P1,
            KitSlot::P2,
            KitSlot::P3,
            KitSlot::P4,
            KitSlot::P5,
            KitSlot::P6,
            KitSlot::P7,
            KitSlot::P8,
            KitSlot::P9,
        ];
        let note_scope = || Scope::File {
            export_id: INPUT,
            path: path_scope(note_path),
        };
        for entry in note::color_entries(note_text).kits {
            let goalkeeper = entry.line.to_ascii_lowercase().contains("gk:");
            let slot = if goalkeeper {
                if gk_taken {
                    None
                } else {
                    gk_taken = true;
                    Some(KitSlot::G1)
                }
            } else {
                players_taken += 1;
                PLAYER_SLOTS.get(players_taken - 1).copied()
            };
            let Some(slot) = slot else {
                failures
                    .entry(note_path.to_owned())
                    .or_default()
                    .push(if goalkeeper {
                        tool_message(
                            Code::LeftoverDropped,
                            note_scope(),
                            Disposition::DropFile,
                            vec![("line", entry.line)],
                        )
                    } else {
                        unmigrated(
                            note_scope(),
                            Disposition::DropFile,
                            UnmigratedReason::KitEntryPastNinth,
                            None,
                            vec![("line", entry.line)],
                        )
                    });
                continue;
            };
            entry_slots.push(slot);
            match kit_entry(&entry.colors) {
                Some(parsed) => {
                    let colors = format!("{}\n{}\n", parsed.colors[0], parsed.colors[1]);
                    folders.written.push((
                        format!("Kits/{}/colors.txt", slot.as_str()),
                        colors.into_bytes(),
                    ));
                    if let Some(icon) = parsed.icon {
                        folders
                            .written
                            .push((format!("Kits/{}/icon_{icon}", slot.as_str()), Vec::new()));
                    }
                }
                None => {
                    failures
                        .entry(note_path.to_owned())
                        .or_default()
                        .push(unmigrated(
                            note_scope(),
                            Disposition::DropFile,
                            UnmigratedReason::ColorsUnreadable,
                            None,
                            vec![("line", entry.line)],
                        ));
                }
            }
        }
        // Each slot an entry gives and no config does is a placeholder kit,
        // kept with a Warning on the Note.
        for slot in &entry_slots {
            if !decided.contains_key(slot) {
                failures
                    .entry(note_path.to_owned())
                    .or_default()
                    .push(tool_message(
                        Code::KitWithoutConfig,
                        Scope::File {
                            export_id: INPUT,
                            path: path_scope(note_path),
                        },
                        Disposition::Keep,
                        vec![("slot", slot.as_str().to_owned())],
                    ));
            }
        }
    }
    // And each slot a config gives and no entry does, a Warning on the config
    // that became its `config.toml` (every config without a Note).
    for (slot, decided) in &decided {
        if !entry_slots.contains(slot) {
            failures
                .entry(decided.path.clone())
                .or_default()
                .push(tool_message(
                    Code::ConfigWithoutKitEntry,
                    Scope::File {
                        export_id: INPUT,
                        path: path_scope(decided.path),
                    },
                    Disposition::Keep,
                    vec![("slot", slot.as_str().to_owned())],
                ));
        }
    }

    // `Kit Textures`, a file directly in the folder alone. Step 10's
    // leftovers, which neither pass below consumes: a file below a
    // subfolder, a name `texture_slot` does not read, and — a `Full`
    // export's alone — a texture naming a slot no config and no Note
    // entry gives. A `Midcup` export's such texture is that kit's texture
    // update and migrates, the folder holding no `config.toml`.
    let slots: BTreeSet<KitSlot> = decided
        .keys()
        .copied()
        .chain(entry_slots.iter().copied())
        .collect();
    for file in files {
        let Some((top, name)) = file.split_once('/') else {
            continue;
        };
        if !top.eq_ignore_ascii_case("kit textures") {
            continue;
        }
        if name.contains('/')
            || texture_slot(name).is_none_or(|(slot, _, _)| full && !slots.contains(&slot))
        {
            folders.leftovers.insert(file.clone());
        }
    }
    // Of two landing on one folded name a `.dds` wins over an `.ftex`
    // whatever the input order (step 5, `u0XXXp1.dds` before `u0XXXp1.ftex`,
    // the DDS kept); between two of one kind the first by input path wins.
    // The `.dds` pass runs first, so an `.ftex` finding its name taken
    // loses, reported with `other` the input path of the texture that took
    // it. An `.ftex` is converted to the DDS it holds, one that does not
    // convert reported as a config that does not decode is.
    let mut taken: BTreeMap<String, String> = BTreeMap::new();
    for ftex_pass in [false, true] {
        for file in files {
            let Some((top, name)) = file.split_once('/') else {
                continue;
            };
            if !top.eq_ignore_ascii_case("kit textures") || folders.leftovers.contains(file) {
                continue;
            }
            let Some((slot, rest, ftex)) = texture_slot(name) else {
                continue;
            };
            if ftex != ftex_pass {
                continue;
            }
            let output = format!("Kits/{}/kit{rest}", slot.as_str());
            if let Some(winner) = taken.get(&vtree::fold_name(&output)) {
                let winner = winner.clone();
                failures
                    .entry(file.as_str().to_owned())
                    .or_default()
                    .push(unmigrated(
                        Scope::File {
                            export_id: INPUT,
                            path: path_scope(file),
                        },
                        Disposition::DropFile,
                        UnmigratedReason::TextureNameTaken,
                        Some(winner),
                        vec![],
                    ));
                folders.consumed.insert(file.clone());
                continue;
            }
            taken.insert(vtree::fold_name(&output), file.clone());
            if ftex {
                match read(file) {
                    Ok(bytes) => {
                        match ftex::ftex_to_dds(&bytes) {
                            Ok(dds) => {
                                folders.written.push((output.clone(), dds));
                                folders.converted.push((file.clone(), output));
                            }
                            Err(error) => failures
                                .entry(file.as_str().to_owned())
                                .or_default()
                                .push(unmigrated(
                                    Scope::File {
                                        export_id: INPUT,
                                        path: path_scope(file),
                                    },
                                    Disposition::DropFile,
                                    UnmigratedReason::TextureUndecodable,
                                    None,
                                    vec![("error", error.to_string())],
                                )),
                        }
                    }
                    Err(failure) => failures
                        .entry(file.as_str().to_owned())
                        .or_default()
                        .push(read_failed(INPUT, failure, Disposition::DropFile)),
                }
            } else {
                folders.copies.push((file.clone(), output));
            }
            folders.consumed.insert(file.clone());
        }
    }

    // The textures each kit holds before any copy of its own, by slot then
    // by folded stem (`Kits/<slot>/<name>`): the copy pass's source pool —
    // a copy is never the source of another, and a `.ftex` converted into
    // `written` is no copy's source either.
    let mut held: BTreeMap<KitSlot, BTreeMap<String, (String, String)>> = BTreeMap::new();
    for (input, output) in &folders.copies {
        if let Some(slot) = output.split('/').nth(1).and_then(KitSlot::parse) {
            held.entry(slot)
                .or_default()
                .insert(folded_stem(output), (input.clone(), output.clone()));
        }
    }
    // "The kit holds its own" reads every file the kit folder gets, a
    // converted `.ftex`'s `.dds` in `written` as a copied `.dds`'s: a field
    // naming a texture the kit already ships gets no copy.
    let mut own: BTreeMap<KitSlot, BTreeSet<String>> = BTreeMap::new();
    for output in folders
        .written
        .iter()
        .map(|(output, _)| output)
        .chain(folders.copies.iter().map(|(_, output)| output))
    {
        if let Some(slot) = output.split('/').nth(1).and_then(KitSlot::parse) {
            own.entry(slot).or_default().insert(folded_stem(output));
        }
    }

    // The copy (step 5): in slot order, each config's `back`, `chest`, `leg`,
    // `name` field (the `kit` field is never read). A field naming the kit's
    // own texture of that stem does nothing; one naming another texture — a
    // slot and a rest — gets a copy of the named slot's output texture of
    // `kit<rest>` under `kit_<field>.<the source's extension>`, when there
    // is a source and the kit holds no file of the field's name.
    const FIELD_STEMS: [(usize, &str); 4] = [(1, "back"), (2, "chest"), (3, "leg"), (4, "name")];
    for (slot, decided) in &decided {
        for (index, field) in FIELD_STEMS {
            let Some((named, rest)) = field_texture(&decided.fields[index], *slot) else {
                continue;
            };
            let stem = format!("kit_{field}");
            if named == *slot && vtree::fold_name(&format!("kit{rest}")) == vtree::fold_name(&stem)
            {
                continue;
            }
            if own
                .get(slot)
                .is_some_and(|stems| stems.contains(&vtree::fold_name(&stem)))
            {
                continue;
            }
            let wanted = vtree::fold_name(&format!("kit{rest}"));
            let Some((input, source)) = held.get(&named).and_then(|files| files.get(&wanted))
            else {
                continue;
            };
            let extension = source.rsplit_once('.').map(|(_, ext)| ext).unwrap_or("");
            folders.copies.push((
                input.clone(),
                format!("Kits/{}/{stem}.{extension}", slot.as_str()),
            ));
            let source_stem = source
                .rsplit('/')
                .next()
                .and_then(|file| file.rsplit_once('.'))
                .map(|(stem, _)| stem)
                .unwrap_or_default();
            let from = format!("{}/{source_stem}", named.as_str());
            failures
                .entry(decided.path.clone())
                .or_default()
                .push(tool_message(
                    Code::KitTextureCopied,
                    Scope::File {
                        export_id: INPUT,
                        path: path_scope(decided.path),
                    },
                    Disposition::Keep,
                    vec![
                        ("kit", slot.as_str().to_owned()),
                        ("stem", stem),
                        ("from", from),
                    ],
                ));
        }
    }

    // The hoist. The kit folders are every slot `KitFolders` writes into,
    // plus the empty `p1` a Full export gains when no player kit is written
    // and the empty `g1` when no `g1` is. With two of them or more, a texture
    // every kit folder holds with byte-identical contents moves to
    // `Kits/all/` under the first kit's spelling, its per-kit copies dropped
    // from `KitFolders`. Not when a kit has no generated file, as a `Midcup`
    // export's texture update has none: its folder could be left with
    // nothing, and the compiler would never see the kit.
    let mut kits: BTreeSet<KitSlot> = BTreeSet::new();
    for output in folders
        .written
        .iter()
        .map(|(output, _)| output)
        .chain(folders.copies.iter().map(|(_, output)| output))
    {
        if let Some(slot) = output.split('/').nth(1).and_then(KitSlot::parse) {
            kits.insert(slot);
        }
    }
    if full {
        // As the shared validation gives a Full export its empty kits: `p1`
        // only when no player slot is written, `g1` only when no `g1` is.
        if !kits.iter().any(|slot| *slot != KitSlot::G1) {
            kits.insert(KitSlot::P1);
        }
        if !kits.contains(&KitSlot::G1) {
            kits.insert(KitSlot::G1);
        }
    }
    let generated = |slot: &KitSlot| {
        let folder = format!("Kits/{}/", slot.as_str());
        folders
            .written
            .iter()
            .any(|(output, _)| output.starts_with(&folder))
    };
    let mut export_findings = Vec::new();
    if kits.len() >= 2 && kits.iter().all(generated) {
        // Per kit, folded stem → index into `copies` (its own texture files
        // alone: written files are never hoisted).
        let per_kit: Vec<BTreeMap<String, usize>> = kits
            .iter()
            .map(|slot| {
                folders
                    .copies
                    .iter()
                    .enumerate()
                    .filter(|(_, (_, output))| {
                        output.starts_with(&format!("Kits/{}/", slot.as_str()))
                    })
                    .map(|(index, (_, output))| (folded_stem(output), index))
                    .collect()
            })
            .collect();
        let mut dropped = BTreeSet::new();
        for (stem, first_index) in &per_kit[0] {
            let first_index = *first_index;
            // Every other kit must hold the stem before any byte is read, and
            // the first kit's texture is read once for all the compares; a
            // read failure is no match (the copy's own read reports it).
            if !per_kit[1..]
                .iter()
                .all(|kit_files| kit_files.contains_key(stem))
            {
                continue;
            }
            let Ok(first_bytes) = read(&folders.copies[first_index].0) else {
                continue;
            };
            let shared = per_kit[1..].iter().all(|kit_files| {
                read(&folders.copies[kit_files[stem]].0).is_ok_and(|bytes| bytes == first_bytes)
            });
            if !shared {
                continue;
            }
            // Each kit's input keeps the output its copy held in its own
            // folder, recorded before the first copy's rewrite and the
            // rest's drop.
            for kit_files in &per_kit {
                let index = kit_files[stem];
                folders.hoisted.push(folders.copies[index].clone());
            }
            let file = folders.copies[first_index]
                .1
                .rsplit('/')
                .next()
                .expect("a copy's output always holds a file name")
                .to_owned();
            folders.copies[first_index].1 = format!("Kits/all/{file}");
            for kit_files in &per_kit[1..] {
                dropped.insert(kit_files[stem]);
            }
            export_findings.push(tool_message(
                Code::KitTextureHoisted,
                Scope::Export { export_id: INPUT },
                Disposition::Keep,
                vec![(
                    "stem",
                    file.rsplit_once('.')
                        .map(|(stem, _)| stem)
                        .unwrap_or(&file)
                        .to_owned(),
                )],
            ));
        }
        folders.copies = std::mem::take(&mut folders.copies)
            .into_iter()
            .enumerate()
            .filter(|(index, _)| !dropped.contains(index))
            .map(|(_, copy)| copy)
            .collect();
    }

    // The findings in input-path order (`files` is sorted): the decisions
    // were met slot by slot; the export-scoped findings (the hoists) come
    // last, met last.
    for file in files {
        if let Some(messages) = failures.remove(file.as_str()) {
            folders.findings.extend(messages);
        }
    }
    folders.findings.extend(failures.into_values().flatten());
    folders.findings.extend(export_findings);
    folders
}

#[cfg(test)]
mod tests;
