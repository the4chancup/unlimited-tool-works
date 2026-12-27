//! Hand-made mip levels as files beside a texture:
//! the `_mip` suffix a level file's name carries, and the pairing of level files to the
//! texture of their stem in the same folder. Pure functions: the deep pass's findings and
//! the textures task's conversion both call them, so `check` and `compile` agree.

use std::collections::{BTreeMap, BTreeSet};

use aesthetics_export::{FileDescriptor, mips_alpha};
use dds_convert::TextureRole;
use vtree::ScopePath;

use crate::deep::relative;
use crate::plan::roles::file_stem;
use crate::processing::texture_role;

/// The levels a `<stem>_mip` name gives: `first` and, for `_mipN-M`, `last`; `None` for
/// `_mipN+`, which gives `first` and every smaller level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Levels {
    /// The first level named, level 0 being the texture itself.
    pub(crate) first: u32,
    /// The last level of a `_mipN` or `_mipN-M` name; `None` for `_mipN+`.
    pub(crate) last: Option<u32>,
}

/// The stem without its `_mip` suffix and the levels it names, `Err` when the suffix is
/// invalid (level 0, a range starting at 0, or a range whose end comes before its start);
/// `None` when the stem carries no suffix. `_mip` matches in any case, must be the stem's
/// last part and needs at least one digit after it; a number too long for a `u32` makes no
/// suffix.
pub(crate) fn level_suffix(stem: &str) -> Option<(&str, Result<Levels, ()>)> {
    let bytes = stem.as_bytes();
    let at = (0..bytes.len().saturating_sub(3))
        .rev()
        .find(|&i| bytes[i..i + 4].eq_ignore_ascii_case(b"_mip"))?;
    let (base, rest) = (&stem[..at], &stem[at + 4..]);
    let levels = parse_levels(rest)?;
    Some((base, levels))
}

/// `rest`, what follows `_mip`, as the levels it names: `N`, `N-M` or `N+`; `None` when it
/// is no level list at all.
fn parse_levels(rest: &str) -> Option<Result<Levels, ()>> {
    let (first, last) = if let Some(open) = rest.strip_suffix('+') {
        (open, None)
    } else if let Some((start, end)) = rest.split_once('-') {
        (start, Some(end))
    } else {
        (rest, Some(rest))
    };
    let first = level_number(first)?;
    let last = match last {
        Some(end) => Some(level_number(end)?),
        None => None,
    };
    let levels = Levels { first, last };
    let valid = first != 0 && last.is_none_or(|last| last >= first);
    Some(if valid { Ok(levels) } else { Err(()) })
}

/// `digits` as a level number: `None` when it is empty, holds a non-digit or overflows a
/// `u32` (which makes no suffix rather than an invalid one).
fn level_number(digits: &str) -> Option<u32> {
    // `parse` refuses every other malformed number, but reads `+5`.
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// The base and alpha values of a stem's `_mips_alpha` name
/// (`aesthetics_export::mips_alpha`), `Some` only for a well-formed list on a base whose
/// `texture_role` is not `Normal`: a malformed list, or one on a normal map, is no alpha
/// name anywhere but its `texture_mip_invalid`, the file an ordinary texture of its whole
/// stem.
pub(crate) fn alpha_name(stem: &str) -> Option<(&str, Vec<u8>)> {
    let (base, values) = mips_alpha(stem)?;
    let Ok(values) = values else {
        return None;
    };
    (texture_role(base) != TextureRole::Normal).then_some((base, values))
}

/// Whether `stem` carries a `_mips_alpha` list (`alpha_name`) of several values, which gives
/// the texture the full chain even when its file holds the top level alone
/// (`dds_convert::Converter::convert_levels`).
pub(crate) fn alpha_makes_levels(stem: &str) -> bool {
    alpha_name(stem).is_some_and(|(_, values)| values.len() > 1)
}

/// `stem` as the texture it names: the base of a well-formed `_mips_alpha` name
/// (`alpha_name`), else `stem` itself.
pub(crate) fn texture_stem(stem: &str) -> &str {
    alpha_name(stem).map_or(stem, |(base, _)| base)
}

/// The path of each of `textures`, files of the `Common/` texture directory `directory`, as
/// `level_files` pairs it: below the directory, without its extension and its alpha list
/// (`texture_stem`).
pub(crate) fn common_belows<'a>(
    directory: &ScopePath,
    textures: impl IntoIterator<Item = &'a FileDescriptor>,
) -> Vec<String> {
    textures
        .into_iter()
        .map(|file| texture_stem(file_stem(&relative(&file.path, directory))).to_owned())
        .collect()
}

/// Each texture's level files of one folder's pairing: the texture's index into the belows,
/// then each level file's index and the levels its suffix names (`Err` when invalid).
pub(crate) type LevelFiles = BTreeMap<usize, Vec<(usize, Result<Levels, ()>)>>;

/// For textures given by their path below one source folder without extension, each
/// texture's level files. A file pairs when a texture of its stem without the suffix sits
/// beside it, compared on the whole below path case-folded (`vtree::fold_name`), so
/// `jessie/body_mip2` pairs with `jessie/body` and never with the root's `body`. A suffixed
/// file with no such texture is no level file, invalid suffix or not.
pub(crate) fn level_files(belows: &[impl AsRef<str>]) -> LevelFiles {
    // Each below's folded path to its first index: two belows folding equal are one
    // texture's conflict, which the structure pass reports; the first is the one paired.
    let mut textures: BTreeMap<String, usize> = BTreeMap::new();
    for (index, below) in belows.iter().enumerate() {
        textures
            .entry(vtree::fold_name(below.as_ref()))
            .or_insert(index);
    }
    let mut paired: LevelFiles = BTreeMap::new();
    for (index, below) in belows.iter().enumerate() {
        let below = below.as_ref();
        let (parent, name) = match below.rsplit_once('/') {
            Some((parent, name)) => (Some(parent), name),
            None => (None, below),
        };
        let Some((base, levels)) = level_suffix(name) else {
            continue;
        };
        let base_below = match parent {
            Some(parent) => format!("{parent}/{base}"),
            None => base.to_owned(),
        };
        if let Some(&texture) = textures.get(&vtree::fold_name(&base_below))
            && texture != index
        {
            paired.entry(texture).or_default().push((index, levels));
        }
    }
    paired
}

/// The files of `paired`, by their index into the belows, that give a texture some of its
/// levels, so are no textures of their own. One with an invalid suffix gives none: it stays an
/// ordinary texture of its whole stem.
pub(crate) fn valid_level_files(paired: &LevelFiles) -> BTreeSet<usize> {
    paired
        .values()
        .flatten()
        .filter(|(_, levels)| levels.is_ok())
        .map(|&(index, _)| index)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_suffix_is_read_in_any_case_and_gives_its_levels() {
        assert_eq!(
            level_suffix("body_MIP2"),
            Some((
                "body",
                Ok(Levels {
                    first: 2,
                    last: Some(2)
                })
            ))
        );
        assert_eq!(
            level_suffix("body_nrm_mip2"),
            Some((
                "body_nrm",
                Ok(Levels {
                    first: 2,
                    last: Some(2)
                })
            ))
        );
        assert_eq!(
            level_suffix("body_mip2-4"),
            Some((
                "body",
                Ok(Levels {
                    first: 2,
                    last: Some(4)
                })
            ))
        );
        assert_eq!(
            level_suffix("body_mip5+"),
            Some((
                "body",
                Ok(Levels {
                    first: 5,
                    last: None
                })
            ))
        );
    }

    #[test]
    fn level_0_and_a_backwards_range_are_invalid() {
        for stem in ["body_mip0", "body_mip0-2", "body_mip0+", "body_mip5-2"] {
            let (_, levels) = level_suffix(stem).unwrap();
            assert_eq!(levels, Err(()), "{stem}");
        }
    }

    #[test]
    fn a_name_without_a_level_list_carries_no_suffix() {
        for stem in [
            "body_mip",
            "body_mipx",
            "body_mip+5",
            "bodymip2",
            "body_mip2_kit1",
            "body_mip99999999999999999999",
        ] {
            assert_eq!(level_suffix(stem), None, "{stem}");
        }
    }

    #[test]
    fn a_level_file_pairs_only_with_a_texture_of_its_stem_beside_it() {
        // `jessie/body_mip2` pairs with `jessie/body`, never the root's `body`.
        let paired = level_files(&["body", "jessie/body_mip2"]);
        assert!(paired.is_empty());
        let paired = level_files(&["jessie/body", "jessie/body_mip2"]);
        let levels = Levels {
            first: 2,
            last: Some(2),
        };
        assert_eq!(paired, BTreeMap::from([(0, vec![(1, Ok(levels))])]));
        // The pairing folds case.
        let paired = level_files(&["body", "Body_MIP2"]);
        assert_eq!(paired.len(), 1);
    }

    #[test]
    fn a_suffixed_file_with_no_texture_of_its_stem_is_no_level_file() {
        assert!(level_files(&["body_mip0", "body_mip2"]).is_empty());
        assert!(level_files(&["body_mip2", "other"]).is_empty());
    }

    #[test]
    fn an_alpha_name_gives_its_base_and_values_when_it_is_usable() {
        assert_eq!(
            alpha_name("body_mips_alpha255-255-127-0"),
            Some(("body", vec![255, 255, 127, 0]))
        );
        assert_eq!(alpha_name("body"), None);
        // A malformed list and a normal map's name are no alpha name.
        assert_eq!(alpha_name("body_mips_alpha255-300"), None);
        assert_eq!(alpha_name("body_nrm_mips_alpha255-0"), None);
    }

    #[test]
    fn texture_stem_is_the_base_of_an_alpha_name_else_the_stem() {
        assert_eq!(texture_stem("body_mips_alpha255-0"), "body");
        assert_eq!(texture_stem("jessie/body_mips_alpha1-2"), "jessie/body");
        assert_eq!(
            texture_stem("body_mips_alpha255-300"),
            "body_mips_alpha255-300"
        );
        assert_eq!(
            texture_stem("body_nrm_mips_alpha255-0"),
            "body_nrm_mips_alpha255-0"
        );
        assert_eq!(texture_stem("body"), "body");
    }
}
