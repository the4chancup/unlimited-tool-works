//! The models of an old gloves folder that the game never draws: on PES 15
//! to 17 the folder's `glove.xml` types each of its models, and one typed as
//! neither a glove nor a hand (skates and socks typed `parts` and `uniform`)
//! shows nowhere on its wearer.

use std::collections::{BTreeMap, BTreeSet};

use aesthetics_export::{ModelSuffix, model_suffix};

use crate::face_xml::typed_models;
use crate::source::SourceFailure;

/// The input paths, among `files`, of the `.model` files that the `glove.xml`
/// of their own `Gloves/<folder>/` types as neither a glove nor a hand. A
/// model that it also types as one, or does not name, is not here.
pub(crate) fn undrawn_gloves(
    files: &[String],
    mut read: impl FnMut(&str) -> Result<Vec<u8>, SourceFailure>,
) -> BTreeSet<String> {
    let by_path: BTreeMap<String, &String> = files
        .iter()
        .map(|file| (vtree::fold_name(file), file))
        .collect();
    let mut undrawn = BTreeSet::new();
    for (path, file) in &by_path {
        let parts: Vec<&str> = path.split('/').collect();
        let ["gloves", folder, "glove.xml"] = parts[..] else {
            continue;
        };
        let (hands, others): (Vec<_>, Vec<_>) = typed_models(file, &mut read)
            .into_iter()
            .partition(|(model_type, _)| is_hand_type(model_type));
        for (_, below) in &others {
            if below.ends_with(".model")
                && !hands.iter().any(|(_, hand)| hand == below)
                && let Some(&model) = by_path.get(&format!("gloves/{folder}/{below}"))
            {
                undrawn.insert(model.clone());
            }
        }
    }
    undrawn
}

/// Whether `model_type`, a `glove.xml` type, is one of the four that the
/// game draws on a player's hands.
fn is_hand_type(model_type: &str) -> bool {
    matches!(
        model_suffix(model_type),
        Some(ModelSuffix::GloveL | ModelSuffix::GloveR | ModelSuffix::HandL | ModelSuffix::HandR)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `undrawn_gloves` over `files`, every `glove.xml` holding `models`, its
    /// `<model>` lines.
    fn undrawn(files: &[&str], models: &str) -> Vec<String> {
        let files: Vec<String> = files.iter().map(|file| (*file).to_owned()).collect();
        let xml = format!("\u{feff}<?xml version=\"1.0\"?>\n<config>{models}</config>");
        undrawn_gloves(&files, |path| {
            assert!(path.to_lowercase().ends_with("glove.xml"), "{path}");
            Ok(xml.clone().into_bytes())
        })
        .into_iter()
        .collect()
    }

    const SKATES: &str = r#"
        <model level="0" type="handL" material="./materials.mtl" path="./hand_l.model"/>
        <model level="0" type="gloveR" material="./materials.mtl" path="./glove_r.model"/>
        <model level="0" type="uniform" material="./materials.mtl" path="./socks.model"/>
        <model level="0" type="parts" material="./materials.mtl" path="./oral_skates_*.model"/>
        <model level="0" type="parts" material="./materials.mtl" path="./old/skates.model"/>
        <model level="0" type="parts" material="./materials.mtl" path="laces.model"/>
        <model level="0" type="parts" material="./materials.mtl" path="./materials.mtl"/>"#;

    #[test]
    fn a_model_typed_as_no_glove_or_hand_is_undrawn() {
        assert_eq!(
            undrawn(
                &[
                    "Gloves/g1835 - Inline/glove.xml",
                    "Gloves/g1835 - Inline/hand_l.model",
                    "Gloves/g1835 - Inline/glove_r.model",
                    "Gloves/g1835 - Inline/Socks.model",
                    "Gloves/g1835 - Inline/oral_skates_win32.model",
                    "Gloves/g1835 - Inline/old/skates.model",
                    "Gloves/g1840/glove.xml",
                    "Gloves/g1840/socks.model",
                    // Named by a line, but no model.
                    "Gloves/g1835 - Inline/materials.mtl",
                    // Its line's path does not start with `./`.
                    "Gloves/g1835 - Inline/laces.model",
                    // Named by no line.
                    "Gloves/g1835 - Inline/hat.model",
                    // The same name in another folder, and below or above a subfolder.
                    "Gloves/g1836/socks.model",
                    "Gloves/g1835 - Inline/old/socks.model",
                    "Gloves/g1835 - Inline/skates.model",
                    "Boots/g1835 - Inline/socks.model",
                ],
                SKATES,
            ),
            [
                "Gloves/g1835 - Inline/Socks.model",
                "Gloves/g1835 - Inline/old/skates.model",
                "Gloves/g1835 - Inline/oral_skates_win32.model",
                "Gloves/g1840/socks.model",
            ]
        );
    }

    #[test]
    fn only_a_gloves_folder_s_own_glove_xml_types_its_models() {
        for xml in [
            "Boots/k0430/glove.xml",
            "Gloves/glove.xml",
            "Gloves/g1835/old/glove.xml",
            "Gloves/g1835/face.xml",
        ] {
            let folder = xml.rsplit_once('/').unwrap().0;
            let beside = format!("{folder}/socks.model");
            let files = [xml, &beside, "Gloves/g1835/socks.model"];
            assert_eq!(undrawn(&files, SKATES), [""; 0], "{xml}");
        }
    }

    #[test]
    fn a_model_the_xml_also_types_as_a_hand_stays() {
        for types in [["parts", "gloveL"], ["gloveL", "parts"]] {
            let twice = types
                .map(|model_type| format!(r#"<model type="{model_type}" path="./mitten.model"/>"#));
            assert_eq!(
                undrawn(
                    &["Gloves/g1835/glove.xml", "Gloves/g1835/mitten.model"],
                    &twice.concat(),
                ),
                [""; 0],
                "{types:?}"
            );
        }
    }

    #[test]
    fn a_model_without_a_type_stays() {
        assert_eq!(
            undrawn(
                &["Gloves/g1835/glove.xml", "Gloves/g1835/mitten.model"],
                r#"<model path="./mitten.model"/>"#,
            ),
            [""; 0]
        );
    }
}
