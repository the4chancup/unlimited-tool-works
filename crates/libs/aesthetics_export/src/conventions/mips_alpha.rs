//! The `_mips_alpha` name a texture carries to fade its mip levels:
//! `body_mips_alpha255-255-127-0` is the texture `body`, each level's alpha multiplied by
//! its value over 255.

/// The stem without its `_mips_alpha` name and the list it carries: the base and the
/// per-level alpha values, level 0 first, `Err` when the list is malformed (an empty or
/// non-decimal value, a value over 255, a number too long for a `u32`), `None` when the
/// stem carries no alpha name — no `_mips_alpha` part, or an empty base
/// (`_mips_alpha255`). `_mips_alpha` matches in any case, must be the stem's last part
/// and is followed by one or more decimal values joined by `-`.
pub fn mips_alpha(stem: &str) -> Option<(&str, Result<Vec<u8>, ()>)> {
    let bytes = stem.as_bytes();
    let at = (0..bytes.len().saturating_sub(10))
        .rev()
        .find(|&i| bytes[i..i + 11].eq_ignore_ascii_case(b"_mips_alpha"))?;
    let (base, rest) = (&stem[..at], &stem[at + 11..]);
    if base.is_empty() {
        return None;
    }
    Some((base, alpha_values(rest)))
}

/// `rest`, what follows `_mips_alpha`, as the alpha values it lists: `Err` unless it is
/// one or more decimal values joined by `-`, each at most 255.
fn alpha_values(rest: &str) -> Result<Vec<u8>, ()> {
    let mut values = Vec::new();
    for part in rest.split('-') {
        // `parse` refuses every other malformed part, but reads `+5`.
        if !part.bytes().all(|b| b.is_ascii_digit()) {
            return Err(());
        }
        let value: u32 = part.parse().map_err(|_| ())?;
        values.push(u8::try_from(value).map_err(|_| ())?);
    }
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_well_formed_list_gives_the_base_and_its_values() {
        assert_eq!(
            mips_alpha("body_mips_alpha255-255-127-0"),
            Some(("body", Ok(vec![255, 255, 127, 0])))
        );
        assert_eq!(mips_alpha("Body_MIPS_ALPHA0"), Some(("Body", Ok(vec![0]))));
        assert_eq!(
            mips_alpha("jessie/body_mips_alpha1-2"),
            Some(("jessie/body", Ok(vec![1, 2])))
        );
    }

    #[test]
    fn a_malformed_list_is_err() {
        for stem in [
            "body_mips_alpha255-300",
            "body_mips_alpha255--0",
            "body_mips_alpha255-",
            "body_mips_alpha",
            "body_mips_alpha99999999999",
            "body_mips_alpha1-x",
            "body_mips_alpha+5",
        ] {
            let (base, result) = mips_alpha(stem).unwrap();
            assert_eq!(base, "body", "{stem}");
            assert_eq!(result, Err(()), "{stem}");
        }
    }

    #[test]
    fn a_stem_without_the_name_carries_none() {
        for stem in ["body", "_mips_alpha255", "body_mip2"] {
            assert_eq!(mips_alpha(stem), None, "{stem}");
        }
    }

    #[test]
    fn the_marker_with_non_decimal_rest_is_malformed() {
        // `bet` after `_mips_alpha` is no decimal list.
        assert_eq!(mips_alpha("body_mips_alphabet"), Some(("body", Err(()))));
    }
}
