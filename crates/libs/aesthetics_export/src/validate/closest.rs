//! The `closest` context field: the name a misspelled one likely stands for.

use super::folders::stem;

/// The candidate nearest to `name` in edit distance, whatever the case, as it is written.
/// `None` when more than a third of the longer name differs. Of two equally near, the first.
pub(crate) fn closest<S: AsRef<str>>(
    name: &str,
    candidates: impl IntoIterator<Item = S>,
) -> Option<String> {
    let name = vtree::fold_name(name);
    candidates
        .into_iter()
        .filter_map(|candidate| {
            let folded = vtree::fold_name(candidate.as_ref());
            let distance = edit_distance(&name, &folded);
            let longer = name.chars().count().max(folded.chars().count());
            (distance * 3 <= longer).then_some((distance, candidate))
        })
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, candidate)| candidate.as_ref().to_owned())
}

/// `closest` for a file that may be a misspelled marker, which has no extension, `.txt` or
/// `.toml`. Names are compared without it: `ingameface` finds `ingame_face.toml`.
pub(crate) fn marker_closest(name: &str, markers: &[&str]) -> Option<String> {
    let (name, extension) = name.rsplit_once('.').unwrap_or((name, ""));
    if !["", "txt", "toml"]
        .iter()
        .any(|taken| extension.eq_ignore_ascii_case(taken))
    {
        return None;
    }
    let found = closest(name, markers.iter().map(|marker| stem(marker)))?;
    let marker = markers.iter().find(|marker| stem(marker) == found)?;
    Some((*marker).to_owned())
}

/// The fewest characters inserted, removed or replaced that turn `a` into `b`.
fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0; b.len() + 1];
    for (i, &ca) in a.iter().enumerate() {
        current[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            current[j + 1] = (previous[j + 1] + 1)
                .min(current[j] + 1)
                .min(previous[j] + usize::from(ca != cb));
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_name_within_a_third_is_returned_as_written() {
        assert_eq!(closest("Croc", ["Crocs"]).as_deref(), Some("Crocs"));
        assert_eq!(
            closest("p10", ["p1", "p2", "p9", "g1", "all"]).as_deref(),
            Some("p1")
        );
        // Capitals fold for the comparison; the answer keeps the candidate's spelling.
        assert_eq!(closest("crocs", ["Crocs"]).as_deref(), Some("Crocs"));
        assert_eq!(closest("CROCS", ["crocs"]).as_deref(), Some("crocs"));
    }

    #[test]
    fn a_candidate_longer_or_shorter_than_the_name_is_measured_both_ways() {
        assert_eq!(closest("abcde", ["abcdef"]).as_deref(), Some("abcdef"));
        assert_eq!(closest("abcdef", ["abcde"]).as_deref(), Some("abcde"));
    }

    #[test]
    fn nothing_within_a_third_is_none() {
        assert_eq!(closest("Nobody", ["A", "B", "C"]), None);
        // Six characters, three changed: over a third of the longer name.
        assert_eq!(closest("abcdef", ["abcxyz"]), None);
        // One character of two.
        assert_eq!(closest("gk", ["g1"]), None);
        // Five characters, the first two too many: every one of them counts.
        assert_eq!(closest("xyabc", ["abc"]), None);
    }

    #[test]
    fn the_limit_is_a_third_of_the_longer_name() {
        // Six characters, two changed: exactly a third, still a match.
        assert_eq!(closest("abcdef", ["abxyef"]).as_deref(), Some("abxyef"));
        // Three characters are a third of the longer name, and half of the shorter.
        assert_eq!(
            closest("abcdef", ["abcXYZdef"]).as_deref(),
            Some("abcXYZdef")
        );
    }

    #[test]
    fn the_nearest_wins_over_an_earlier_name_within_the_limit() {
        // Two characters away, then one.
        assert_eq!(
            closest("Croc 2", ["Crocs", "Crocs 2"]).as_deref(),
            Some("Crocs 2")
        );
        assert_eq!(closest("Croc 2", ["Crocs"]).as_deref(), Some("Crocs"));
    }

    #[test]
    fn of_two_at_one_distance_the_first_given_wins() {
        assert_eq!(
            closest("abc", ["xbc", "abd", "aac"]).as_deref(),
            Some("xbc")
        );
    }

    #[test]
    fn a_marker_is_compared_by_its_stem_and_named_as_written() {
        let markers = ["fpc_on", "fpc_off", "ingame_face.toml"];
        assert_eq!(
            marker_closest("fpc-on", &markers).as_deref(),
            Some("fpc_on")
        );
        assert_eq!(
            marker_closest("pre fox.txt", &["pre-fox", "fox"]).as_deref(),
            Some("pre-fox")
        );
        assert_eq!(
            marker_closest("ingameface", &markers).as_deref(),
            Some("ingame_face.toml")
        );
        assert_eq!(marker_closest("fpc_on.psd", &markers), None);
        assert_eq!(marker_closest("qqqqqq", &markers), None);
    }
}
