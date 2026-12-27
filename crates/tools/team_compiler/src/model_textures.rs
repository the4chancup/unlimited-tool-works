//! The findings on the textures an FMDL's meshes use, `fmdl_texture_not_found` and
//! `fmdl_texture_kit_path` (`spec/team_compiler/pipeline.md` "A texture a model names must
//! exist"). Both are decided before any task runs, so `check` reports them too. Whether a
//! texture is supplied is `deep::supply`, which a `.mtl`'s paths go through as well. A `.model`
//! converted to FMDL gets neither: its paths are its `.mtl`'s (`mtl_texture_not_found`).

use std::collections::{BTreeMap, BTreeSet};
use std::iter;

use aesthetics_export::{
    FileDescriptor, FileKind, ResolvedAestheticsExport, SharedKind, ValidatedAestheticsExport,
    common_link_target,
};
use fmdl::ops::paths::TexturePath;
use pes_version::{Engine, PesVersion};
use studio_core::{Disposition, ExportId, Message, Scope};
use vtree::ScopePath;

use crate::deep::{Supply, TextureSources, held_textures, named_on_folder, supply};
use crate::kit_variants::kit_lookup_keys;
use crate::messages::{Code, tool_message};
use crate::mip_levels;
use crate::paths::{FOX_COMMON_DIRECTORY, is_kit_texture_directory};
use crate::plan::ids::shared_folders_taking_ids;
use crate::plan::mapped_players;
use crate::plan::roles::{
    FolderModels, ModelPackage, PlayerFile, below_common, combined_folders, common_folder,
    file_stem, is_direct_root_folder_file, is_read_common_file, linked_common_files,
    part_source_models, player_file, selected_common_model,
};
use crate::texture_lookup::{TextureFolders, TexturePlace};
use crate::user_face_xml::{TEAM_COMMON_FOLDER, TEAM_FOLDER};

/// A folder a model folder's packages are built from: its path, its files, and the models
/// planning gives it there.
type Source<'a> = (&'a ScopePath, &'a [FileDescriptor], &'a FolderModels);

/// `fmdl_texture_not_found` and `fmdl_texture_kit_path` for `resolved`: one Warning per texture
/// path in each package of a model folder, naming the first model of the package that uses it,
/// on the model folder, which is kept. `used_textures` holds the
/// texture paths each FMDL's meshes use, by export path, and `installed` the stems the installed
/// CPKs hold in the team's Common output (`None` when they cannot be looked in: a `Common/` path
/// the export does not hold is then missing). Empty for a pre-Fox target, whose packages hold
/// `.model`s.
pub(crate) fn model_texture_messages(
    resolved: &ResolvedAestheticsExport,
    version: PesVersion,
    export_id: ExportId,
    hand_weighted: &BTreeSet<ScopePath>,
    used_textures: &BTreeMap<ScopePath, Vec<TexturePath>>,
    installed: Option<&BTreeSet<String>>,
) -> Vec<Message> {
    let engine = version.engine();
    match engine {
        Engine::Fox => {}
        Engine::PreFox => return Vec::new(),
    }
    let export = &resolved.export;
    let linked_common = linked_common_files(export);
    let lookup = Lookup {
        export,
        export_id,
        common: export
            .common
            .iter()
            .filter(|file| {
                file.kind == FileKind::Texture
                    && is_read_common_file(&file.path, engine, &linked_common)
            })
            .collect(),
        used_textures,
        installed,
        engine,
    };
    let mut messages = Vec::new();
    for player in mapped_players(export) {
        let combined = combined_folders(export, player, engine, hand_weighted);
        let (own, combined_models) = part_source_models(
            &player.path,
            &player.files,
            None,
            player.has_no_face_folder(),
            &combined,
            engine,
        );
        let held = held_textures(&player.path, &player.files, &own, &combined, engine);
        let sources: Vec<Source> = iter::once((&player.path, player.files.as_slice(), &own))
            .chain(
                combined
                    .iter()
                    .zip(&combined_models)
                    .map(|((_, shared), models)| (&shared.path, shared.files.as_slice(), models)),
            )
            .collect();
        messages.extend(lookup.folder_messages(&player.path, held.folders().0, &sources));
    }
    for kind in [SharedKind::Boots, SharedKind::Gloves] {
        for folder in shared_folders_taking_ids(export, engine, kind, hand_weighted) {
            let models = FolderModels::of_shared(&folder.path, &folder.files, kind, engine);
            let held = held_textures(&folder.path, &folder.files, &models, &[], engine);
            let source = (&folder.path, folder.files.as_slice(), &models);
            messages.extend(lookup.folder_messages(&folder.path, held.folders().0, &[source]));
        }
    }
    messages
}

/// What every model folder of an export is looked up with.
struct Lookup<'a> {
    export: &'a ValidatedAestheticsExport,
    export_id: ExportId,
    /// The `Common/` textures the target packs.
    common: Vec<&'a FileDescriptor>,
    used_textures: &'a BTreeMap<ScopePath, Vec<TexturePath>>,
    installed: Option<&'a BTreeSet<String>>,
    engine: Engine,
}

impl Lookup<'_> {
    /// The messages of the model folder at `folder`, whose packages are built from `sources`
    /// and whose textures, those of every source, are `textures`. A source's own model may use
    /// any of them, the nearest to it first; a `Common/` model a link names uses `Common/`'s
    /// alone.
    fn folder_messages(
        &self,
        folder: &ScopePath,
        textures: &TextureFolders,
        sources: &[Source],
    ) -> Vec<Message> {
        let common = CommonTextures::of(&self.common, sources);
        let common_root = common_folder();
        let mut messages = Vec::new();
        // The texture paths each package has a message for.
        let mut warned: Vec<(ModelPackage, String)> = Vec::new();
        for &(source, files, models) in sources {
            for file in files {
                let (package, model, textures, root) = match player_file(source, file, models) {
                    Some(PlayerFile::Model { package, .. }) => (package, file, textures, source),
                    Some(PlayerFile::CommonModel { package, .. }) => {
                        let linked = common_link_target(&file.path, source).and_then(|linked| {
                            selected_common_model(&self.export.common, &linked, self.engine)
                        });
                        match linked {
                            Some(model) => (package, model, &common.textures, &common_root),
                            None => continue,
                        }
                    }
                    _ => continue,
                };
                // Only FMDLs have an entry, so a `.model` is passed over here.
                let Some(paths) = self.used_textures.get(&model.path) else {
                    continue;
                };
                let held: Vec<&TexturePlace> = textures
                    .nearest_first(root, &model.path)
                    .into_iter()
                    .map(|(place, _)| place)
                    .collect();
                let places = TextureSources {
                    held: &held,
                    below: (textures, root, &model.path),
                    common: &common.stems,
                    common_below: &common.belows,
                    installed: self.installed,
                };
                for path in paths {
                    let code = if is_kit_texture_directory(&path.directory) {
                        Code::FmdlTextureKitPath
                    } else {
                        match supply(&mtl_spelling(path), &places) {
                            Supply::Supplied => continue,
                            Supply::Missing => Code::FmdlTextureNotFound,
                        }
                    };
                    // A model's texture table, or two parts of one package, may name one
                    // path twice.
                    let texture = format!("{}{}", path.directory, path.file_name);
                    let named = (package, texture.clone());
                    if warned.contains(&named) {
                        continue;
                    }
                    warned.push(named);
                    messages.push(tool_message(
                        code,
                        Scope::Folder {
                            export_id: self.export_id,
                            path: folder.clone(),
                        },
                        Disposition::Keep,
                        vec![
                            ("model", named_on_folder(&model.path, folder)),
                            ("texture", texture),
                        ],
                    ));
                }
            }
        }
        messages
    }
}

/// The textures a model folder's Common paths may name: the `Common/` ones the target packs,
/// and those its sources' texture links stand for.
#[derive(Default)]
struct CommonTextures {
    /// By the `Common/` folder holding each, which a `Common/` model's own paths resolve in.
    textures: TextureFolders,
    /// The stems of those directly in `Common/` (`TextureSources::common`).
    stems: BTreeSet<String>,
    /// Every one's path below `Common/` (`TextureSources::common_below`).
    belows: BTreeSet<String>,
}

impl CommonTextures {
    fn of(common: &[&FileDescriptor], sources: &[Source]) -> CommonTextures {
        let mut held = CommonTextures::default();
        for file in common {
            let below = mip_levels::texture_stem(file_stem(below_common(&file.path)));
            held.textures.insert(true, below);
            held.belows.extend(kit_lookup_keys(below));
            if is_direct_root_folder_file(&file.path) {
                held.stems.extend(kit_lookup_keys(below));
            }
        }
        for &(source, files, models) in sources {
            for file in files {
                if let Some(PlayerFile::CommonTexture(below)) = player_file(source, file, models) {
                    held.textures.insert_link(true, &below);
                    held.belows.extend(kit_lookup_keys(&below));
                }
            }
        }
        held
    }
}

/// `path` as a `.mtl` names the same file, the form `deep::supply` reads: the team's Common
/// folder as `team_common_folder/` (the inverse of `paths::export_fmdl_directory`), any other
/// directory as the model writes it.
fn mtl_spelling(path: &TexturePath) -> String {
    let team_common = vtree::fold_name(&format!("{FOX_COMMON_DIRECTORY}{TEAM_FOLDER}/"));
    let below_common = vtree::fold_name(&path.directory)
        .strip_prefix(&team_common)
        .and_then(|rest| rest.strip_suffix("sourceimages/"))
        .map(|below| format!("{TEAM_COMMON_FOLDER}{below}"));
    let directory = below_common.as_deref().unwrap_or(&path.directory);
    format!("{directory}{}", path.file_name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::resolved;

    /// `found_with`, no model carrying hand weights.
    fn found_in(
        files: &[&str],
        used: &[(&str, (&str, &str))],
    ) -> Vec<(String, String, String, String)> {
        found_with(files, &[], used)
    }

    /// The findings, as (code, folder, model, texture), on an export of `/co/`'s player 05 for
    /// PES 2021 that holds `files`, those at `hand_weighted` carrying hand weights, the meshes of
    /// the models `used` names using the texture each is beside, as (directory, file name).
    fn found_with(
        files: &[&str],
        hand_weighted: &[&str],
        used: &[(&str, (&str, &str))],
    ) -> Vec<(String, String, String, String)> {
        let files: Vec<(&str, u64)> = files.iter().map(|path| (*path, 1)).collect();
        let resolved = resolved("co Midcup Textures", &files, &[], None);
        let used_textures = used
            .iter()
            .map(|(model, (directory, file_name))| {
                let path = TexturePath {
                    file_name: (*file_name).to_owned(),
                    directory: (*directory).to_owned(),
                };
                // A mesh each: a model's texture table may name one path twice.
                (ScopePath::new(model).unwrap(), vec![path.clone(), path])
            })
            .collect();
        let hand_weighted = hand_weighted
            .iter()
            .map(|path| ScopePath::new(path).unwrap())
            .collect();
        let messages = model_texture_messages(
            &resolved,
            PesVersion::Pes21,
            ExportId(0),
            &hand_weighted,
            &used_textures,
            Some(&BTreeSet::new()),
        );
        messages
            .iter()
            .map(|message| {
                assert_eq!(
                    (message.severity, message.disposition),
                    (studio_core::Severity::Warning, Disposition::Keep)
                );
                let Scope::Folder { path, .. } = &message.scope else {
                    panic!("{:?}", message.scope);
                };
                let [(model_key, model), (texture_key, texture)] = message.context.as_slice()
                else {
                    panic!("{:?}", message.context);
                };
                assert_eq!(
                    (model_key.as_str(), texture_key.as_str()),
                    ("model", "texture")
                );
                (
                    message.code.code.to_string(),
                    path.as_str().to_owned(),
                    model.clone(),
                    texture.clone(),
                )
            })
            .collect()
    }

    /// Player 05's folder, with a hair model and a face model.
    const FACE_AND_HAIR: [&str; 2] = [
        "Players/05 - A/face_high.fmdl",
        "Players/05 - A/hair_high.fmdl",
    ];

    /// `code` on player 05's folder, about `model` and `texture`, as `found_in` gives it.
    fn on_05(code: &str, model: &str, texture: &str) -> (String, String, String, String) {
        [code, "Players/05 - A", model, texture]
            .map(str::to_owned)
            .into()
    }

    #[test]
    fn a_missing_texture_two_parts_of_one_package_name_is_warned_once() {
        let missing = ("./", "missing.dds");
        let warned = |model| on_05("fmdl_texture_not_found", model, "./missing.dds");
        let [face, hair] = FACE_AND_HAIR;
        // Each part alone warns once, naming itself; together they warn once, the first
        // part's the one named.
        assert_eq!(
            found_in(&FACE_AND_HAIR, &[(face, missing)]),
            [warned("face_high.fmdl")]
        );
        assert_eq!(
            found_in(&FACE_AND_HAIR, &[(hair, missing)]),
            [warned("hair_high.fmdl")]
        );
        assert_eq!(
            found_in(&FACE_AND_HAIR, &[(face, missing), (hair, missing)]),
            [warned("face_high.fmdl")]
        );
    }

    #[test]
    fn a_missing_texture_two_packages_name_is_warned_for_each() {
        let missing = ("./", "missing.dds");
        let boots = "Players/05 - A/boots.fmdl";
        let [face, _] = FACE_AND_HAIR;
        assert_eq!(
            found_in(&[boots, face], &[(boots, missing), (face, missing)]),
            ["boots.fmdl", "face_high.fmdl"].map(|model| on_05(
                "fmdl_texture_not_found",
                model,
                "./missing.dds"
            ))
        );
    }

    #[test]
    fn missing_textures_two_parts_name_differently_are_two_warnings() {
        let [face, hair] = FACE_AND_HAIR;
        // The first part's file name, in another folder.
        let used = [
            (face, ("./", "missing.dds")),
            (hair, ("./textures/", "missing.dds")),
        ];
        assert_eq!(
            found_in(&FACE_AND_HAIR, &used),
            [
                on_05("fmdl_texture_not_found", "face_high.fmdl", "./missing.dds"),
                on_05(
                    "fmdl_texture_not_found",
                    "hair_high.fmdl",
                    "./textures/missing.dds"
                ),
            ]
        );
    }

    #[test]
    fn a_kit_texture_path_two_parts_name_is_warned_once() {
        let kit = (crate::paths::KIT_TEXTURE_DIRECTORY, "u0714p1.dds");
        let used = FACE_AND_HAIR.map(|model| (model, kit));
        assert_eq!(
            found_in(&FACE_AND_HAIR, &used),
            [on_05(
                "fmdl_texture_kit_path",
                "face_high.fmdl",
                &format!("{}u0714p1.dds", crate::paths::KIT_TEXTURE_DIRECTORY)
            )]
        );
    }

    #[test]
    fn a_combined_folder_s_model_finds_the_player_s_textures_and_is_named_by_its_own_path() {
        let missing = ("./", "sole.dds");
        // His own part makes the link combine: a boots model, nothing for a face, and for the
        // gloves the hands split off his face model.
        for (own, link, shared, hand_weighted) in [
            (
                "boots.fmdl",
                "Crocs.boots",
                "Boots/Crocs/boots.fmdl",
                &[][..],
            ),
            (
                "face_diff.bin",
                "Round.face",
                "Faces/Round/hair_high.fmdl",
                &[],
            ),
            (
                "face_high.fmdl",
                "Crocs.gloves",
                "Gloves/Crocs/glove_l.fmdl",
                &["Players/05 - A/face_high.fmdl"],
            ),
        ] {
            let [own, link, sole] =
                [own, link, "sole.dds"].map(|name| format!("Players/05 - A/{name}"));
            let used = [(shared, missing)];
            assert_eq!(
                found_with(&[&own, &link, shared], hand_weighted, &used),
                [on_05("fmdl_texture_not_found", shared, "./sole.dds")]
            );
            assert_eq!(
                found_with(&[&own, &link, shared, &sole], hand_weighted, &used),
                []
            );
        }
    }

    #[test]
    fn a_shared_face_s_model_is_warned_about_on_each_player_who_lacks_its_texture() {
        let round = "Faces/Round/hair_high.fmdl";
        let used = [(round, ("./", "skin.dds"))];
        let links = ["Players/05 - A/Round.face", "Players/06 - B/Round.face"];
        let skins = ["Players/05 - A/skin.dds", "Players/06 - B/skin.dds"];
        let both = [&links[..], &skins, &[round]].concat();
        assert_eq!(found_in(&both, &used), []);
        let sixth = [&links[..], &skins[1..], &[round]].concat();
        assert_eq!(
            found_in(&sixth, &used),
            [on_05("fmdl_texture_not_found", round, "./skin.dds")]
        );
        let fifth = [&links[..], &skins[..1], &[round]].concat();
        let mut on_06 = on_05("fmdl_texture_not_found", round, "./skin.dds");
        on_06.1 = "Players/06 - B".to_owned();
        assert_eq!(found_in(&fifth, &used), [on_06]);
    }

    #[test]
    fn a_common_model_finds_common_s_textures_and_not_the_player_s() {
        let model = "Common/legs_boots.fmdl";
        let link = "Players/05 - A/legs_boots.fmdl.common";
        let own = "Players/05 - A/skin.dds";
        let used = [(model, ("./", "skin.dds"))];
        assert_eq!(
            found_in(&[model, link, own], &used),
            [on_05("fmdl_texture_not_found", model, "./skin.dds")]
        );
        assert_eq!(found_in(&[model, link, "Common/skin.dds"], &used), []);
    }

    #[test]
    fn only_a_texture_the_target_packs_from_common_supplies_a_common_path() {
        let model = "Players/05 - A/face_high.fmdl";
        let jessie = "/Assets/pes16/model/character/common/team_folder/jessie/sourceimages/";
        for (directory, held, supplied) in [
            (COMMON_TEAM_FOLDER, &["Common/skin.dds"][..], true),
            // Not a texture, though of its stem.
            (COMMON_TEAM_FOLDER, &["Common/skin.fmdl"], false),
            // No link reaches the subfolder, so nothing of it is packed.
            (jessie, &["Common/jessie/skin.dds"], false),
            // Another player's link reaches it, so it is packed for the whole team.
            (
                jessie,
                &[
                    "Common/jessie/skin.dds",
                    "Players/06 - B/jessie/skin.dds.common",
                ],
                true,
            ),
            // The short forms: the team's Common, a subfolder of it, and the game's own.
            ("team_common_folder/", &["Common/skin.dds"], true),
            ("team_common_folder/", &["Common/hair.dds"], false),
            (
                "team_common_folder/jessie/",
                &[
                    "Common/jessie/skin.dds",
                    "Players/06 - B/jessie/skin.dds.common",
                ],
                true,
            ),
            ("team_common_folder/jessie/", &["Common/skin.dds"], false),
            ("common_folder/", &[], true),
        ] {
            let files = [&[model], held].concat();
            let warned = found_in(&files, &[(model, (directory, "skin.dds"))]);
            assert_eq!(
                warned.is_empty(),
                supplied,
                "{directory} {held:?}: {warned:?}"
            );
        }
    }

    /// The export file at `path`, as the structure pass describes it.
    fn file(path: &str) -> FileDescriptor {
        let path = ScopePath::new(path).unwrap();
        FileDescriptor {
            size: 1,
            kind: aesthetics_export::classify(path.name()),
            source: path.clone(),
            path,
        }
    }

    /// What the check makes of the FMDL texture path `directory` + `file_name` for player 05's
    /// `x.fmdl`: his folder's textures `held` at their paths below it and its links `linked`,
    /// `Common/`'s textures `common` at their paths below `Common/`, each without its extension,
    /// and the installed CPKs' `installed` the same way (`None`: they cannot be looked in).
    fn fmdl_supply(
        directory: &str,
        file_name: &str,
        held: &[&str],
        linked: &[&str],
        common: &[&str],
        installed: Option<&[&str]>,
    ) -> Supply {
        let folder = ScopePath::new("Players/05 - A").unwrap();
        let model = file("Players/05 - A/x.fmdl");
        let mut files = vec![model.clone()];
        files.extend(
            held.iter()
                .map(|below| file(&format!("{folder}/{below}.dds"))),
        );
        files.extend(
            linked
                .iter()
                .map(|below| file(&format!("{folder}/{below}.dds.common"))),
        );
        let common: Vec<FileDescriptor> = common
            .iter()
            .map(|below| file(&format!("Common/{below}.dds")))
            .collect();
        let (models, _) = part_source_models(&folder, &files, None, false, &[], Engine::Fox);
        let held = held_textures(&folder, &files, &models, &[], Engine::Fox);
        let folders = held.folders().0;
        let places: Vec<&TexturePlace> = folders
            .nearest_first(&folder, &model.path)
            .into_iter()
            .map(|(place, _)| place)
            .collect();
        let common = CommonTextures::of(
            &common.iter().collect::<Vec<_>>(),
            &[(&folder, files.as_slice(), &models)],
        );
        let installed = installed.map(|stems| {
            stems
                .iter()
                .flat_map(|stem| kit_lookup_keys(stem))
                .collect::<BTreeSet<String>>()
        });
        let spelled = mtl_spelling(&TexturePath {
            file_name: file_name.to_owned(),
            directory: directory.to_owned(),
        });
        supply(
            &spelled,
            &TextureSources {
                held: &places,
                below: (folders, &folder, &model.path),
                common: &common.stems,
                common_below: &common.belows,
                installed: installed.as_ref(),
            },
        )
    }

    /// Team 714's Common texture directory as an FMDL writes it.
    const COMMON_TEAM_FOLDER: &str =
        "/Assets/pes16/model/character/common/team_folder/sourceimages/";

    #[test]
    fn a_dummy_or_game_supplied_stem_is_never_looked_for() {
        for file_name in ["dummy_kit.dds", "dummy_kit_srm.dds", "Dummy_Kit.dds"] {
            assert_eq!(
                fmdl_supply(COMMON_TEAM_FOLDER, file_name, &[], &[], &[], None),
                Supply::Supplied,
                "{file_name}"
            );
        }
        // A path naming the game's own files is not looked in either.
        let game = "/Assets/pes16/model/character/common/sourceimages/";
        assert_eq!(
            fmdl_supply(game, "skin.dds", &[], &[], &[], None),
            Supply::Supplied
        );
        // Not a stand-in: looked for like any other stem.
        assert_eq!(
            fmdl_supply("team_common_folder/", "dummy.dds", &[], &[], &[], None),
            Supply::Missing
        );
    }

    #[test]
    fn a_common_path_is_supplied_by_common_a_link_or_an_installed_cpk() {
        let missing = Some(&[][..]);
        assert_eq!(
            fmdl_supply(COMMON_TEAM_FOLDER, "hair.dds", &[], &[], &["hair"], missing),
            Supply::Supplied
        );
        assert_eq!(
            fmdl_supply(COMMON_TEAM_FOLDER, "hair.dds", &[], &["hair"], &[], missing),
            Supply::Supplied
        );
        // Stems and directories compare folded.
        let shouted = "/ASSETS/pes16/model/character/common/TEAM_FOLDER/SOURCEIMAGES/";
        assert_eq!(
            fmdl_supply(shouted, "Hair.dds", &[], &[], &["hair"], missing),
            Supply::Supplied
        );
        assert_eq!(
            fmdl_supply(shouted, "Hair.dds", &[], &[], &[], missing),
            Supply::Missing
        );
        assert_eq!(
            fmdl_supply(
                COMMON_TEAM_FOLDER,
                "pants_kitN.dds",
                &[],
                &[],
                &["pants_kit1"],
                missing
            ),
            Supply::Supplied
        );
        assert_eq!(
            fmdl_supply(
                COMMON_TEAM_FOLDER,
                "pants_kitN.dds",
                &[],
                &[],
                &["socks_kit1"],
                missing
            ),
            Supply::Missing
        );
        assert_eq!(
            fmdl_supply(
                COMMON_TEAM_FOLDER,
                "hair.dds",
                &[],
                &["face"],
                &["skin"],
                Some(&["hair"])
            ),
            Supply::Supplied
        );
        assert_eq!(
            fmdl_supply(
                COMMON_TEAM_FOLDER,
                "hair.dds",
                &[],
                &["face"],
                &["skin"],
                Some(&["skin"])
            ),
            Supply::Missing
        );
        assert_eq!(
            fmdl_supply(
                COMMON_TEAM_FOLDER,
                "hair.dds",
                &[],
                &["face"],
                &["skin"],
                None
            ),
            Supply::Missing
        );
    }

    #[test]
    fn an_installed_cpk_holding_a_variant_of_a_kit_reference_s_set_supplies_it() {
        // The installed stems are already the team's, below `Common/` as the export's are.
        let installed = Some(&["pants_kit1", "hair"][..]);
        // The installed stem is lowercase; the model's `Hair.dds` still finds it.
        assert_eq!(
            fmdl_supply(COMMON_TEAM_FOLDER, "Hair.dds", &[], &[], &[], installed),
            Supply::Supplied
        );
        assert_eq!(
            fmdl_supply(
                COMMON_TEAM_FOLDER,
                "pants_kitN.dds",
                &[],
                &[],
                &[],
                installed
            ),
            Supply::Supplied
        );
        assert_eq!(
            fmdl_supply(
                COMMON_TEAM_FOLDER,
                "pants_kit1.dds",
                &[],
                &[],
                &[],
                installed
            ),
            Supply::Supplied
        );
        assert_eq!(
            fmdl_supply(
                COMMON_TEAM_FOLDER,
                "socks_kitN.dds",
                &[],
                &[],
                &[],
                installed
            ),
            Supply::Missing
        );
        assert_eq!(
            fmdl_supply(
                COMMON_TEAM_FOLDER,
                "pants_kit2.dds",
                &[],
                &[],
                &[],
                installed
            ),
            Supply::Missing
        );
    }

    #[test]
    fn an_installed_cpk_holding_a_kit_folder_member_supplies_the_set_s_reference() {
        // The installed CPK's `kit1/armor_bsm` alone supplies the `kitN/` subdirectory the
        // model names, filed under the set's `kitN` key too.
        let kitn = "/Assets/pes16/model/character/common/team_folder/kitN/sourceimages/";
        let installed = Some(&["kit1/armor_bsm"][..]);
        assert_eq!(
            fmdl_supply(kitn, "armor_bsm.dds", &[], &[], &[], installed),
            Supply::Supplied
        );
        assert_eq!(
            fmdl_supply(kitn, "other.dds", &[], &[], &[], installed),
            Supply::Missing
        );
    }

    #[test]
    fn a_common_path_into_a_subfolder_is_looked_up_at_that_path() {
        let jessie = "/Assets/pes16/model/character/common/team_folder/jessie/sourceimages/";
        let missing = Some(&[][..]);
        assert_eq!(
            fmdl_supply(jessie, "hair.dds", &[], &[], &[], missing),
            Supply::Missing
        );
        assert_eq!(
            fmdl_supply(jessie, "hair.dds", &[], &[], &[], None),
            Supply::Missing
        );
        // `Common/`'s own `hair.dds` is not at that path, which resolves there alone.
        assert_eq!(
            fmdl_supply(jessie, "hair.dds", &[], &[], &["hair"], missing),
            Supply::Missing
        );
        // `Common/jessie/hair.dds`, a link standing for it, and an installed CPK each
        // supply it.
        assert_eq!(
            fmdl_supply(jessie, "hair.dds", &[], &["jessie/hair"], &[], missing),
            Supply::Supplied
        );
        assert_eq!(
            fmdl_supply(jessie, "hair.dds", &[], &[], &["jessie/hair"], missing),
            Supply::Supplied
        );
        assert_eq!(
            fmdl_supply(jessie, "hair.dds", &[], &[], &[], Some(&["jessie/hair"])),
            Supply::Supplied
        );
    }

    #[test]
    fn a_common_path_into_a_kitn_folder_is_supplied_by_a_member_of_its_set() {
        // The `kitN/` subdirectory stands for the set of its `kit1`-`kit9` siblings:
        // `Common/kit1/armor.dds`, `Common/kitF/armor.dds`, a link standing for one, and
        // an installed CPK's copy each supply it; missing with none of them.
        let kitn = "/Assets/pes16/model/character/common/team_folder/kitN/sourceimages/";
        let missing = Some(&[][..]);
        for common in [&["kit1/armor"][..], &["kitF/armor"][..]] {
            assert_eq!(
                fmdl_supply(kitn, "armor.dds", &[], &[], common, missing),
                Supply::Supplied,
                "{common:?}"
            );
        }
        assert_eq!(
            fmdl_supply(kitn, "armor.dds", &[], &["kit1/armor"], &[], missing),
            Supply::Supplied
        );
        assert_eq!(
            fmdl_supply(kitn, "armor.dds", &[], &[], &[], Some(&["kit1/armor"])),
            Supply::Supplied
        );
        assert_eq!(
            fmdl_supply(kitn, "armor.dds", &[], &[], &[], missing),
            Supply::Missing
        );
        assert_eq!(
            fmdl_supply(kitn, "armor.dds", &[], &[], &[], None),
            Supply::Missing
        );
        // A `kitF/` path names no file: missing even when `Common/kitF/armor.dds` is held.
        let kitf = "/Assets/pes16/model/character/common/team_folder/kitF/sourceimages/";
        assert_eq!(
            fmdl_supply(kitf, "armor.dds", &[], &[], &["kitF/armor"], missing),
            Supply::Missing
        );
    }

    #[test]
    fn a_path_below_the_file_s_folder_resolves_at_that_path_alone() {
        // `./textures/` names a path below the model's own folder: only the texture of its
        // stem there supplies it.
        assert_eq!(
            fmdl_supply(
                "./textures/",
                "skin.dds",
                &["textures/skin"],
                &[],
                &[],
                None
            ),
            Supply::Supplied
        );
        // `Common/`'s own `skin.dds` is not at that path.
        assert_eq!(
            fmdl_supply("./textures/", "skin.dds", &[], &[], &["skin"], None),
            Supply::Missing
        );
        // A `dummy_` stem is never looked for.
        assert_eq!(
            fmdl_supply("./textures/", "dummy_kit.dds", &[], &[], &[], None),
            Supply::Supplied
        );
        // A bare `./` or an empty directory names the file's own folder, resolved nearest
        // first like any other name: nothing held there is missing.
        for directory in ["./", ""] {
            assert_eq!(
                fmdl_supply(directory, "missing.dds", &[], &[], &[], None),
                Supply::Missing,
                "{directory:?}"
            );
            assert_eq!(
                fmdl_supply(directory, "dummy_kit.dds", &[], &[], &[], None),
                Supply::Supplied,
                "{directory:?}"
            );
        }
        assert_eq!(
            fmdl_supply("./", "skin.dds", &["skin"], &[], &[], None),
            Supply::Supplied
        );
    }

    #[test]
    fn an_fmdl_directory_is_respelled_as_a_mtl_names_the_same_file() {
        let spelled = |directory: &str, file_name: &str| {
            mtl_spelling(&TexturePath {
                file_name: file_name.to_owned(),
                directory: directory.to_owned(),
            })
        };
        // The inverse of `paths::export_fmdl_directory`, `team_folder` in any letter case.
        for directory in [
            COMMON_TEAM_FOLDER,
            "/Assets/pes16/model/character/common/TEAM_FOLDER/sourceimages/",
        ] {
            assert_eq!(
                spelled(directory, "skin.dds"),
                "team_common_folder/skin.dds",
                "{directory}"
            );
        }
        assert_eq!(
            spelled(
                "/Assets/pes16/model/character/common/Team_Folder/jessie/sourceimages/",
                "skin.dds"
            ),
            "team_common_folder/jessie/skin.dds"
        );
        // Every other directory is unchanged: the game's own, a bare one, `./textures/`.
        for directory in [
            "/Assets/pes16/model/character/common/sourceimages/",
            "/Assets/pes16/model/character/uniform/texture/kit1/",
            "team_common_folder/",
            "./",
            "./textures/",
            "",
        ] {
            assert_eq!(
                spelled(directory, "skin.dds"),
                format!("{directory}skin.dds"),
                "{directory}"
            );
        }
    }
}
