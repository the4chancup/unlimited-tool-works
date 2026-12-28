//! Which model folders show the team's kit: those holding a model that uses a texture the game
//! changes with the kit picked (`spec/model_format.md` "Kit-dependent assets (`kitN`)"), or a
//! material that the game shows as the kit because of its model's type: one that no `.mtl` defines,
//! or one with a kit's shader.
//! Planning reads them for the star rating of a player whose body is hidden
//! (`plan::patch::patch_team`).

use std::collections::BTreeMap;
use std::slice;

use aesthetics_export::{KitToken, common_link_target, kit_path_token};
use fmdl::ops::paths::TexturePath;
use vtree::ScopePath;

use super::model::MaterialRead;
use super::pairings::{Pairing, undefined_names, used_names};
use super::{KeptCommon, ReadFolder};
use crate::face_xml::{UndefinedLook, is_drawn_as_kit};
use crate::mtl_search::model_type;
use crate::paths::kit_stand_in_game_name;
use crate::plan::roles::{PlayerFile, player_file, selected_common_model};
use crate::texture_lookup::split;

/// Whether the texture at `path`, as a model or a `.mtl` names it, changes with the kit picked:
/// the path holds the `kitN` token (`./kitN/shirt.dds`, `shirt_kitN.dds`), or the file is a kit
/// stand-in (`team_kit.dds`). One kit's own file (`shirt_kit1.dds`) does not, nor does a `kitF`
/// path, which finds nothing.
fn follows_kit(path: &str) -> bool {
    let (_, file_name) = split(path);
    matches!(kit_path_token(path), Some((KitToken::Reference, _)))
        || kit_stand_in_game_name(file_name).is_some()
}

/// Whether a model of the folder `read`, its own or a `Common/` one it links, has a mesh using a
/// texture that follows the kit, or a material that the game shows as the kit because of the model's
/// type: one that its `.mtl` does not define (`UndefinedLook`), or one with a kit's shader, whatever
/// colour picture it names (`is_drawn_as_kit`). `used_textures` are the texture paths of the folder's
/// own FMDLs, `pairings` its `.model`s with their `.mtl`s, and `materials` the materials of both.
/// A file the pass did not read is in none of them. A linked FMDL counts on PES 18 to 21 alone:
/// the earlier games store no star rating.
pub(super) fn shows_kit(
    read: &ReadFolder,
    used_textures: &BTreeMap<ScopePath, Vec<TexturePath>>,
    pairings: &[Pairing],
    materials: &BTreeMap<ScopePath, Vec<MaterialRead>>,
    common: &KeptCommon,
) -> bool {
    let linked = read
        .files
        .iter()
        .filter(|file| {
            matches!(
                player_file(read.path, file, read.models),
                Some(PlayerFile::CommonModel { .. })
            )
        })
        .filter_map(|link| common_link_target(&link.path, read.path))
        .filter_map(|below| selected_common_model(&common.files, &below, read.models.engine()))
        .filter_map(|model| common.used_textures.get(&model.path));
    let fmdl_shows = used_textures
        .values()
        .chain(linked)
        .flatten()
        .any(|texture| follows_kit(&format!("{}{}", texture.directory, texture.file_name)));
    let pairing_shows = |pairing: &Pairing| {
        let (Some(model), Some(mtl)) = (pairing.model, pairing.mtl) else {
            return false;
        };
        let xml_type = model_type(&pairing.file.path, model, read.xml_materials);
        if UndefinedLook::of(&xml_type) == UndefinedLook::Kit
            && !undefined_names(pairing, common, materials).is_empty()
        {
            return true;
        }
        // This pairing's alone: another model of the `.mtl` may have another type.
        let used = used_names(slice::from_ref(pairing), &mtl.path, materials, common);
        common
            .materials_of(&mtl.path, materials)
            .into_iter()
            .flatten()
            .filter(|material| used.contains(material.name.as_str()))
            .any(|material| {
                is_drawn_as_kit(&material.shader, &xml_type)
                    || material.paths.iter().any(|path| follows_kit(path))
            })
    };
    fmdl_shows || pairings.iter().any(pairing_shows)
}

#[cfg(test)]
mod tests {
    use fmdl::FmdlFile;
    use fmdl::ops::paths::rewrite_texture_paths;
    use pes_version::PesVersion;

    use super::*;
    use crate::deep::tests::{materials_naming, pass_for, pre_fox_fixture};
    use crate::test_files::clean_model;
    use crate::testing::scratch;

    #[test]
    fn a_path_follows_the_kit_by_its_kitn_token_or_as_a_stand_in() {
        for (path, follows) in [
            ("./kitN/shirt.dds", true),
            ("./shirt_kitN.dds", true),
            (
                "/Assets/pes16/model/character/common/team_folder/kitN/sourceimages/shirt.dds",
                true,
            ),
            ("team_kit.dds", true),
            ("./Team_GK_Kit_Back.dds", true),
            ("./skin.dds", false),
            ("./shirt_kit1.dds", false),
            ("./kit1/shirt.dds", false),
            ("./shirt_kitF.dds", false),
            ("./team_kitten.dds", false),
            ("./skitN.dds", false),
        ] {
            assert_eq!(follows_kit(path), follows, "{path}");
        }
    }

    /// `clean_model()`, its `team_kit.dds` renamed `used`, with `unused` added to its texture
    /// table, which no mesh uses.
    fn model_naming(used: &str, unused: &str) -> Vec<u8> {
        let mut file = FmdlFile::read(&clean_model()).unwrap();
        file.textures.push(file.textures[0].clone());
        let last = file.textures.len() - 1;
        let mut index = 0;
        rewrite_texture_paths(&mut file, |path| {
            if index == last {
                unused.clone_into(&mut path.file_name);
            } else if path.file_name == "team_kit.dds" {
                used.clone_into(&mut path.file_name);
            }
            index += 1;
        })
        .unwrap();
        file.write()
    }

    #[test]
    fn a_folder_shows_the_kit_only_by_a_texture_a_mesh_uses() {
        let temp = scratch("deep_shows_kit");
        let pass = pass_for(
            PesVersion::Pes21,
            temp.path(),
            &[
                (
                    "Players/05 - A/body.fmdl",
                    model_naming("skin.dds", "shirt_kitN.dds"),
                ),
                (
                    "Players/06 - B/arms.fmdl",
                    model_naming("skin.dds", "skin.dds"),
                ),
                (
                    "Players/06 - B/body.fmdl",
                    model_naming("shirt_kitN.dds", "skin.dds"),
                ),
                // The model binds `card` alone.
                (
                    "Players/07 - C/body.model",
                    pre_fox_fixture("cardhead_face_high.model"),
                ),
                (
                    "Players/07 - C/body.mtl",
                    materials_naming(&[
                        ("card", &["./skin.dds"]),
                        ("unused", &["./shirt_kitN.dds"]),
                    ]),
                ),
            ],
            &[],
            &[],
        );
        let shown: Vec<&str> = pass.shows_kit.iter().map(ScopePath::as_str).collect();
        assert_eq!(shown, ["Players/06 - B"]);
    }
}
