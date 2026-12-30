//! Where compiled content goes inside the CPK, for the Fox versions (PES 18-21) and, for the
//! faces, the shared boots and gloves, a model folder's textures, the team's Common output, the
//! kits and the logo, the pre-Fox ones (PES 15-17) too:
//! `spec/team_compiler/pipeline.md` "Game paths reference". The CPK paths have no leading `/`.
//! The portrait path is `pes_savefile::portrait::portrait_path`'s, shared with the
//! Save editor.

use std::path::{Path, PathBuf};
use std::{fs, io};

use aesthetics_export::RefSlot;
use anyhow::{Context, bail};
use pes_version::{Engine, PesVersion};
use vtree::ScopePath;

use crate::plan::roles::{ModelPackage, file_stem};
use crate::texture_lookup;
use crate::user_face_xml::{COMMON_FOLDER, TEAM_COMMON_FOLDER, TEAM_FOLDER, after_prefix};

/// The team id the referees' content carries in game paths and FMDL texture paths
/// (`common/999/Ref A/`). It is not a `TeamId`: no teams-list row has it, and nothing is
/// written to a team record under it.
pub(crate) const REFEREE_TEAM_ID: u16 = 999;

/// The collar the referees' marker takes: on Fox the marker model is written as this collar of
/// the referees' own (`referee_marker`) and the referee kit configs name it. It is past every
/// stock collar a kit config's byte can name: the stock 9xx collars lie past it, but no byte
/// can hold them.
pub(crate) const REFEREE_MARKER_COLLAR: u8 = 255;

/// The game path of the pre-Fox referee template tree's prop texture, the one the game draws
/// under the referee on PES 2015 to 2017, which the marker replaces.
pub(crate) const REFEREE_PROP_TEXTURE: &str =
    "common/character1/model/character/parts/referee/incom_bsm.dds";

/// The folder of the referee kit configs in the refs CPK, loose files as the referee template
/// tree ships them (`referee_DEF_1.bin` and the rest).
pub(crate) const REFEREE_KIT_CONFIGS: &str =
    "common/character0/model/character/uniform/team/referee/";

/// The bin holding every team's kit configs, keyed by entry name.
pub(crate) const UNIFORM_PARAMETER: &str =
    "common/character0/model/character/uniform/team/UniformParameter.bin";

/// The bin holding every team's colors, one record per team; the same path on every version.
pub(crate) const TEAM_COLOR: &str = "common/etc/TeamColor.bin";

/// The bin holding every team's kit menu colors and icons, one record per team; the same path
/// on every version.
pub(crate) const UNI_COLOR: &str = "common/character0/model/character/uniform/team/UniColor.bin";

/// What a model package's game folder is named by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PackageKey {
    /// A team player's package: his player id for the face, his boots or gloves id for
    /// the other two (`face/real/71405`, `k0625`, `g0625`).
    Id(u32),
    /// Referee slot NN's package: `face/real/referee0NN`, `k99NN`, `g99NN`.
    Referee(RefSlot),
}

/// The game folder of one `package` by `key`, without the `Asset/` or `/Assets/pes16/` head
/// the CPK paths and the FMDL texture paths put before it: the player id for the face, the
/// four-digit boots or gloves id for the other two (`k0625`, `g0625`); for referee slot NN
/// `referee0NN`, `k99NN` and `g99NN` ("Game paths reference").
fn model_folder(package: ModelPackage, key: PackageKey) -> String {
    match (package, key) {
        (ModelPackage::Face, PackageKey::Id(id)) => format!("model/character/face/real/{id}"),
        (ModelPackage::Boots, PackageKey::Id(id)) => format!("model/character/boots/k{id:04}"),
        (ModelPackage::Gloves, PackageKey::Id(id)) => format!("model/character/glove/g{id:04}"),
        (ModelPackage::Face, PackageKey::Referee(slot)) => {
            format!("model/character/face/real/referee{:03}", slot.get())
        }
        (ModelPackage::Boots, PackageKey::Referee(slot)) => {
            format!("model/character/boots/k99{:02}", slot.get())
        }
        (ModelPackage::Gloves, PackageKey::Referee(slot)) => {
            format!("model/character/glove/g99{:02}", slot.get())
        }
    }
}

/// The folder of one `package` (its `.fpk` and `.fpkd`), by `key`.
pub(crate) fn package_folder(package: ModelPackage, key: PackageKey) -> String {
    format!("Asset/{}/#Win", model_folder(package, key))
}

/// The pre-Fox folder of one `package` by `key`
/// (`common/character0/model/character/face/real/71405`, `…/boots/k0644`): for the face, the
/// face CPK is this path with `.cpk`, and each of its entries is a file of this folder, its own
/// entries repeating the outer path as the game's face CPKs do; the boots and the gloves are
/// loose files in it.
pub(crate) fn pre_fox_package_folder(package: ModelPackage, key: PackageKey) -> String {
    format!("common/character0/{}", model_folder(package, key))
}

/// Where a model folder's textures go, which its models' texture paths name and its textures
/// task writes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TextureHome {
    /// A player folder's: the team's per-player common subfolder, keyed by the source
    /// folder's name, so a folder several slots map emits its textures once.
    PlayerCommon {
        /// The source folder's name (`05 - A`).
        folder_name: String,
    },
    /// A shared boots or gloves folder's: the output's own folder, beside its package (on
    /// pre-Fox beside its models, which name them `./<stem>.dds`), so the one output every
    /// linking player loads carries its own textures. Only the boots and the gloves are built
    /// this way; a shared face has no output of its own.
    SharedOutput {
        /// The output's package, boots or gloves.
        package: ModelPackage,
        /// Its id from the team's block: a shared one, or its one wearer's exclusive one.
        id: u32,
    },
}

/// The directory a model names a texture by, for a texture at a subdirectory below a texture
/// home's root (`""` or ending in `/`, `texture_lookup::split`): `prefix`, the subdirectory,
/// then `suffix`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TextureDirectory {
    prefix: String,
    suffix: &'static str,
}

impl TextureDirectory {
    /// A directory below which a texture's subdirectory follows directly (suffix `""`): the
    /// team's Common output's (`common_texture_directory`), and on pre-Fox a `Common/`
    /// directory's place in it (`common_subpath`), whose textures a model names by stem alone.
    pub(crate) fn plain(directory: String) -> TextureDirectory {
        TextureDirectory {
            prefix: directory,
            suffix: "",
        }
    }

    /// The directory a model names a texture at `subdirectory` below the home's root by.
    pub(crate) fn of(&self, subdirectory: &str) -> String {
        format!("{}{subdirectory}{}", self.prefix, self.suffix)
    }
}

impl TextureHome {
    /// The directory a model's texture paths name for a texture here, on a target of `engine`,
    /// for team `team_id`: an FMDL texture-path table's on Fox, a `.mtl` sampler's on pre-Fox.
    /// A texture of a subfolder is named at its subdirectory below the folder's, which on a
    /// Fox player's home comes before `sourceimages/`
    /// (`/Assets/pes16/model/character/common/714/05 - A/jessie/sourceimages/` for `jessie/`),
    /// the layout of a `Common/` subfolder's texture too.
    pub(crate) fn directory(&self, engine: Engine, team_id: u16) -> TextureDirectory {
        let (prefix, suffix) = match (engine, self) {
            (Engine::Fox, TextureHome::PlayerCommon { folder_name }) => (
                format!("/Assets/pes16/model/character/common/{team_id}/{folder_name}/"),
                "sourceimages/",
            ),
            (Engine::Fox, TextureHome::SharedOutput { package, id }) => (
                format!(
                    "/Assets/pes16/{}/",
                    model_folder(*package, PackageKey::Id(*id))
                ),
                "",
            ),
            (Engine::PreFox, TextureHome::PlayerCommon { folder_name }) => (
                format!("model/character/uniform/common/{team_id}/{folder_name}/"),
                "",
            ),
            // The game's own boots `.mtl` files name their textures beside them.
            (Engine::PreFox, TextureHome::SharedOutput { .. }) => ("./".to_owned(), ""),
        };
        TextureDirectory { prefix, suffix }
    }

    /// The CPK path of the texture at `below` here, its path below its source folder without
    /// its extension (`skin`, or `jessie/skin` for a subfolder's, `PlayerFile::Texture`),
    /// converted for a target of `engine` (an FTEX on Fox, a DDS on pre-Fox), for team
    /// `team_id`: in the directory a model names it in (`directory`). On Fox the platform
    /// folder `#windx11` sits in that directory, just before the texture's name, which is
    /// where the game looks for the FTEX of a path a model names
    /// (`jessie/sourceimages/#windx11/skin.ftex` for `jessie/sourceimages/skin`).
    pub(crate) fn texture(&self, engine: Engine, team_id: u16, below: &str) -> String {
        let (subdirectory, name) = texture_lookup::split(below);
        match (engine, self) {
            (Engine::Fox, TextureHome::PlayerCommon { folder_name }) => format!(
                "Asset/model/character/common/{team_id}/{folder_name}/{subdirectory}sourceimages/#windx11/{name}.ftex"
            ),
            (Engine::Fox, TextureHome::SharedOutput { package, id }) => format!(
                "Asset/{}/{subdirectory}#windx11/{name}.ftex",
                model_folder(*package, PackageKey::Id(*id))
            ),
            (Engine::PreFox, TextureHome::PlayerCommon { folder_name }) => format!(
                "common/character1/model/character/uniform/common/{team_id}/{folder_name}/{below}.dds"
            ),
            (Engine::PreFox, TextureHome::SharedOutput { package, id }) => format!(
                "{}/{below}.dds",
                pre_fox_package_folder(*package, PackageKey::Id(*id))
            ),
        }
    }

    /// `path`, an entry `texture` wrote for `engine`/`team_id`, back to the texture's path
    /// below this home with its extension (`jessie/skin.dds`, `kit1/armor_bsm.ftex`): the
    /// home's prefix and the platform marker (`sourceimages/#windx11/`, `#windx11/`;
    /// nothing on pre-Fox) dropped. `None` when `path` is none of this home's.
    pub(crate) fn texture_below(&self, engine: Engine, team_id: u16, path: &str) -> Option<String> {
        let (prefix, marker) = match (engine, self) {
            (Engine::Fox, TextureHome::PlayerCommon { folder_name }) => (
                format!("Asset/model/character/common/{team_id}/{folder_name}/"),
                "sourceimages/#windx11/",
            ),
            (Engine::Fox, TextureHome::SharedOutput { package, id }) => (
                format!("Asset/{}/", model_folder(*package, PackageKey::Id(*id))),
                "#windx11/",
            ),
            (Engine::PreFox, TextureHome::PlayerCommon { folder_name }) => (
                format!(
                    "common/character1/model/character/uniform/common/{team_id}/{folder_name}/"
                ),
                "",
            ),
            (Engine::PreFox, TextureHome::SharedOutput { package, id }) => (
                format!("{}/", pre_fox_package_folder(*package, PackageKey::Id(*id))),
                "",
            ),
        };
        let rest = path.strip_prefix(&prefix)?;
        let at = if marker.is_empty() {
            rest.len()
        } else {
            // The last marker's: a subdirectory spelling it is the texture's own.
            rest.rfind(marker)?
        };
        Some(format!("{}{}", &rest[..at], &rest[at + marker.len()..]))
    }
}

/// The directory a model's texture paths name for a texture of the team's Common output, on a
/// target of `engine`, for team `team_id`
/// (`spec/team_compiler/pipeline.md` "Game paths reference"). It is an FMDL texture-path
/// table's on Fox and a `.mtl` sampler's on pre-Fox, where it is also the directory a
/// `face.xml` names a Common model or `.mtl` by. A texture that resolves into the export's
/// `Common/` folder stays there, packed once for every player pointing at it.
pub(crate) fn common_texture_directory(engine: Engine, team_id: u16) -> String {
    match engine {
        Engine::Fox => format!("/Assets/pes16/model/character/common/{team_id}/sourceimages/"),
        Engine::PreFox => format!("model/character/uniform/common/{team_id}/"),
    }
}

/// The directory a model names a texture of the team's Common output at `subdirectory`
/// below `Common/` by (`TextureDirectory::of`): on Fox `/Assets/pes16/model/character/common/<team>/`,
/// the subdirectory, then `sourceimages/`, as a player's home names its subfolder's; on
/// pre-Fox `common_texture_directory` and the subdirectory. `of("")` is `common_texture_directory`.
pub(crate) fn common_home(engine: Engine, team_id: u16) -> TextureDirectory {
    match engine {
        Engine::Fox => TextureDirectory {
            prefix: format!("/Assets/pes16/model/character/common/{team_id}/"),
            suffix: "sourceimages/",
        },
        Engine::PreFox => TextureDirectory::plain(common_texture_directory(engine, team_id)),
    }
}

/// The CPK path of the texture at `below` below `Common/` without its extension (`hair`,
/// `jessie/hair`) of the team's Common output, converted for a target of `engine` (an FTEX on
/// Fox, a DDS on pre-Fox), for team `team_id`: on Fox its directory goes before
/// `sourceimages/`, as a texture of a `Common/` subfolder packs.
pub(crate) fn common_texture(engine: Engine, team_id: u16, below: &str) -> String {
    let (subdirectory, name) = texture_lookup::split(below);
    match engine {
        Engine::Fox => {
            format!(
                "Asset/model/character/common/{team_id}/{subdirectory}sourceimages/#windx11/{name}.ftex"
            )
        }
        Engine::PreFox => pre_fox_common_file(team_id, &format!("{below}.dds")),
    }
}

/// `path`, an entry `common_texture` wrote for team `team_id` of either engine, back to
/// the texture's path below `Common/` with its extension (`jessie/hair.ftex`,
/// `kit1/armor_bsm.ftex`): the Common home's prefix and, on Fox, the platform marker
/// (`sourceimages/#windx11/`) dropped. `None` when `path` is none of `common_texture`'s.
pub(crate) fn common_texture_below(team_id: u16, path: &str) -> Option<String> {
    const MARKER: &str = "sourceimages/#windx11/";
    if let Some(rest) = path.strip_prefix(&format!("Asset/model/character/common/{team_id}/")) {
        let at = rest.rfind(MARKER)?;
        Some(format!("{}{}", &rest[..at], &rest[at + MARKER.len()..]))
    } else {
        path.strip_prefix(&format!(
            "common/character1/model/character/uniform/common/{team_id}/"
        ))
        .map(str::to_owned)
    }
}

/// The CPK path of the file `name` in team `team_id`'s pre-Fox Common output: where a `Common/`
/// model goes under its packed name and a `Common/` `.mtl` under its own.
pub(crate) fn pre_fox_common_file(team_id: u16, name: &str) -> String {
    format!(
        "common/character1/{}{name}",
        common_texture_directory(Engine::PreFox, team_id)
    )
}

/// The place the output of the `Common/` directory `folder` takes under the team's Common
/// output, prefixed to each of its file names: each segment of `folder` after `Common` followed
/// by `/` (`""` for `Common` itself, `"refkit/"` for `Common/refkit`), since on PES 15-17 a
/// subfolder is packed at its own path.
pub(crate) fn common_subpath(folder: &ScopePath) -> String {
    folder
        .segments()
        .skip(1)
        .map(|segment| format!("{segment}/"))
        .collect()
}

/// The CPK path of collar `id`'s model for a target of `engine`, which replaces the game's own
/// where `id` is a stock collar: the Collars row of "Game paths reference", the id zero-padded
/// to three digits, an FMDL on Fox (`collar_105.fmdl`), a `.model` on pre-Fox (`collar_105.model`).
pub(crate) fn collar(engine: Engine, id: u8) -> String {
    match engine {
        Engine::Fox => format!("Asset/model/character/uniform/nocloth/#Win/collar_{id:03}.fmdl"),
        Engine::PreFox => {
            format!("common/character0/model/character/uniform/nocloth/collar_{id:03}.model")
        }
    }
}

/// The CPK path of the texture of the referees' kit `number`, from 1, on Fox.
pub(crate) fn referee_kit_texture(number: u8) -> String {
    kit_texture(Engine::Fox, &format!("referee_{number}"))
}

/// The CPK path of the entry that is the referees' marker for a target of `engine`: the marker
/// collar's model on Fox, where a referee's kit loads its collar from `referee_collar_<ID>.fmdl`
/// and not from the teams' `collar_<ID>.fmdl`, and the template prop's texture
/// (`REFEREE_PROP_TEXTURE`) on pre-Fox.
/// Only the marker task writes it.
pub(crate) fn referee_marker(engine: Engine) -> String {
    match engine {
        Engine::Fox => format!(
            "Asset/model/character/uniform/nocloth/#Win/referee_collar_{REFEREE_MARKER_COLLAR:03}.fmdl"
        ),
        Engine::PreFox => REFEREE_PROP_TEXTURE.to_owned(),
    }
}

/// The game's kit texture folder, as an FMDL texture path's directory spells it: the modded
/// exe swaps its files per match, so a texture path into it names no fixed kit
/// (`fmdl_texture_kit_path`, `spec/model_format.md` "Kit-dependent assets").
pub(crate) const KIT_TEXTURE_DIRECTORY: &str = "/Assets/pes16/model/character/uniform/texture/";

/// The game's Fox common directory, as an FMDL texture path's directory spells it: the
/// folder below it names the team's Common (`team_folder`, written out as the team's ID)
/// or is the game's own (`sourceimages`), and any other is refused
/// (`fmdl_common_path_invalid`).
pub(crate) const FOX_COMMON_DIRECTORY: &str = "/Assets/pes16/model/character/common/";

/// The directory an export FMDL's texture path names, with the `.mtl`'s two short
/// forms read as their long forms, so a member learns one spelling for both formats
/// (`spec/team_compiler/pipeline.md` "ID replacement"): `team_common_folder/<sub>`
/// (`<sub>` a `Common/` subfolder path or empty) stands for
/// `team_folder/<sub>sourceimages/` below `FOX_COMMON_DIRECTORY`, and `common_folder/`
/// for `sourceimages/` below it, the game's own, both prefixes in any letter case, as
/// `user_face_xml::reference` reads them. Every rule that reads an export FMDL's texture
/// table sees the long form alone; any other directory is returned unchanged, the
/// short forms' own invalid spellings (`common_folder/jessie/`, `common/`) included.
pub(crate) fn export_fmdl_directory(directory: &str) -> String {
    if let Some(sub) = after_prefix(directory, TEAM_COMMON_FOLDER) {
        return format!("{FOX_COMMON_DIRECTORY}{TEAM_FOLDER}/{sub}sourceimages/");
    }
    if directory.eq_ignore_ascii_case(COMMON_FOLDER) {
        return format!("{FOX_COMMON_DIRECTORY}sourceimages/");
    }
    directory.to_owned()
}

/// Whether `directory`, a texture path's directory, is the game's kit texture folder
/// (`KIT_TEXTURE_DIRECTORY`) or below it, folded as texture directories compare.
pub(crate) fn is_kit_texture_directory(directory: &str) -> bool {
    vtree::fold_name(directory).starts_with(&vtree::fold_name(KIT_TEXTURE_DIRECTORY))
}

/// The kit stand-in's prefixes, the Studio spelling and the game's the modded exes
/// substitute (`spec/model_format.md` "Kit-dependent assets"): a file stem is a stand-in
/// when, folded, it is a Studio one alone or followed by `_` and anything (`team_kit`,
/// `team_kit_srm`, `Team_GK_Kit_Back`); `team_kitten` is none. The old spelling, which
/// `dummy_kit_name_old` refuses, is the same test on `dummy_kit` and `dummy_gk_kit`;
/// `dummy_kitten`, `dummy_nrm` and every other `dummy_` stem are no stand-in.
const KIT_STAND_IN: [(&str, &str); 2] =
    [("team_kit", "dummy_kit"), ("team_gk_kit", "dummy_gk_kit")];

/// Which of `prefixes` `stem`, a folded file stem, spells: the prefix alone, or the
/// prefix, `_` and anything after it (`team_kit`, `team_kit_srm`; not `team_kitten`).
fn stand_in_prefix<'a>(stem: &str, prefixes: &'a [&'static str]) -> Option<&'a str> {
    prefixes.iter().copied().find(|prefix| {
        stem == *prefix
            || stem
                .strip_prefix(prefix)
                .is_some_and(|rest| rest.starts_with('_'))
    })
}

/// `name`, a texture file name an export's model or `.mtl` names, when its file stem is a
/// kit stand-in, written in the game's spelling the modded exes substitute: the folded
/// stem with `team_` replaced by `dummy_`, the extension kept (`Team_Kit_Srm.dds` ->
/// `dummy_kit_srm.dds`, `team_gk_kit` -> `dummy_gk_kit`). `None` for any other name
/// (`team_kitten`, `hair.dds`, and the game's own `dummy_` stems included: they are no
/// stand-in). Every rule that reads an export's texture path sees the game's spelling
/// alone.
pub(crate) fn kit_stand_in_game_name(name: &str) -> Option<String> {
    let stem = file_stem(name);
    let folded = vtree::fold_name(stem);
    stand_in_prefix(&folded, &KIT_STAND_IN.map(|(studio, _)| studio))?;
    Some(format!(
        "dummy_{}{}",
        &folded["team_".len()..],
        &name[stem.len()..]
    ))
}

/// Whether the game supplies the texture file `name` a model or `.mtl` names: a stem that,
/// folded, starts `dummy_` (`dummy_nrm`, the old stand-in `dummy_kit`), or a kit stand-in
/// (`team_kit`, `team_gk_kit_back`). The modded exes substitute such a texture, so the
/// compiler never looks it up, and the Export upgrader keeps a path to it as written in an
/// FMDL, and in a `.mtl` when the path is into the team's Common.
pub(crate) fn game_supplied(name: &str) -> bool {
    vtree::fold_name(file_stem(name)).starts_with("dummy_")
        || kit_stand_in_game_name(name).is_some()
}

/// Whether `name`'s file stem is the kit stand-in in its old spelling, the game's — the
/// stand-in test on `dummy_kit` and `dummy_gk_kit` — which `dummy_kit_name_old` refuses:
/// `dummy_kit_srm`, `Dummy_GK_Kit` are, `dummy_kitten`, `dummy_nrm` and every other
/// `dummy_` stem are not.
pub(crate) fn is_old_kit_stand_in(name: &str) -> bool {
    let folded = vtree::fold_name(file_stem(name));
    stand_in_prefix(&folded, &KIT_STAND_IN.map(|(_, game)| game)).is_some()
}

/// The CPK path of one kit texture, by its game name (`u0792g1`, `u0792g1_back`), converted
/// for a target of `engine`: an FTEX on Fox, a DDS on pre-Fox.
pub(crate) fn kit_texture(engine: Engine, name: &str) -> String {
    match engine {
        Engine::Fox => format!("Asset/model/character/uniform/texture/#windx11/{name}.ftex"),
        Engine::PreFox => format!("common/character0/model/character/uniform/texture/{name}.dds"),
    }
}

/// The folder of one team's shared-IDs record in the CPK, a path no game reads. A later
/// `Midcup` export of the team reads the record to keep the shared IDs the team already has.
pub(crate) const SHARED_IDS: &str = "unlimited-tool-works/shared_ids/";

/// The CPK path of team `team_id`'s shared-IDs record (`<team id>.toml` under `SHARED_IDS`).
pub(crate) fn shared_ids(team_id: u16) -> String {
    format!("{SHARED_IDS}{team_id}.toml")
}

/// The team a `SHARED_IDS` entry records, its name `<team id>.toml`; `None` for any other
/// path there.
pub(crate) fn shared_ids_team(path: &str) -> Option<u16> {
    path.strip_prefix(SHARED_IDS)?
        .strip_suffix(".toml")?
        .parse()
        .ok()
}

/// The folder holding a folder per team of loose kit configs, named for the team ID
/// (`kit_config`).
pub(crate) const TEAM_KIT_CONFIGS: &str = "common/character0/model/character/uniform/team/";

/// The CPK path of one kit config, by its entry name (`792_DEF_GK1st_realUni.bin`).
pub(crate) fn kit_config(team_id: u16, entry_name: &str) -> String {
    format!("{TEAM_KIT_CONFIGS}{team_id}/{entry_name}")
}

/// The CPK paths of team `team_id`'s three logo PNGs, the 512-pixel one first, then the 256 and
/// the 128 (`_r_ll`, `_r_l`, `_r`): the same folder on every version, the files named
/// `emblem_0{team id}` up to PES 2019 and `e_000{team id}` from PES 2020.
pub(crate) fn logo(version: PesVersion, team_id: u16) -> [String; 3] {
    let stem = match version {
        PesVersion::Pes15
        | PesVersion::Pes16
        | PesVersion::Pes17
        | PesVersion::Pes18
        | PesVersion::Pes19 => format!("emblem_0{team_id}"),
        PesVersion::Pes20 | PesVersion::Pes21 => format!("e_000{team_id}"),
    };
    ["_r_ll", "_r_l", "_r"].map(|size| format!("common/render/symbol/flag/{stem}{size}.png"))
}

/// The path of the temporary file to write beside `path` and rename onto
/// it: `.{name}-{pid}.tmp` in `path`'s folder, the name carrying the process id so two
/// runs writing into one folder stay apart.
pub(crate) fn temporary_beside(path: &Path) -> PathBuf {
    let name = path.file_name().map_or_else(
        || "file".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    path.with_file_name(format!(".{name}-{}.tmp", std::process::id()))
}

/// Puts `bytes` in place at `path` through a temporary file beside it, renamed onto it, so
/// `path` holds the previous file (or none) or the whole new one. The temporary file's name
/// carries the process id, so two runs writing into one folder stay apart; a failure of the
/// write or the rename removes it. Each failure names the file at `path`, since nobody has seen the
/// temporary one.
pub(crate) fn replace_file(path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    let temporary = temporary_beside(path);
    if let Err(error) = fs::write(&temporary, bytes) {
        if let Err(removal) = fs::remove_file(&temporary) {
            log::debug!("{}: kept: {removal}", temporary.display());
        }
        return Err(error).with_context(|| format!("cannot write {}", path.display()));
    }
    if let Err(error) = fs::rename(&temporary, path) {
        if let Err(removal) = fs::remove_file(&temporary) {
            log::debug!("{}: kept: {removal}", temporary.display());
        }
        return Err(error).with_context(|| format!("cannot replace {}", path.display()));
    }
    Ok(())
}

/// Renames the file or folder at `source` to the path `target`, in its own folder or another
/// one, unless something is already there: `fs::rename` alone would replace a file.
pub(crate) fn rename_entry(source: &Path, target: &Path) -> anyhow::Result<()> {
    let taken = target
        .try_exists()
        .with_context(|| format!("cannot tell whether {} exists", target.display()))?;
    if taken {
        let because = if source.parent() == target.parent() {
            "because the new name is already taken"
        } else {
            "because the folder already has one"
        };
        bail!(rename_refusal(source, target, because));
    }
    rename_over(source, target)
}

/// Renames the file or folder at `source` to the path `target`, replacing a file that is
/// already there.
pub(crate) fn rename_over(source: &Path, target: &Path) -> anyhow::Result<()> {
    fs::rename(source, target).map_err(|error| {
        let refusal = rename_refusal(source, target, rename_refused_because(error.kind()));
        anyhow::Error::new(error).context(refusal)
    })
}

/// What is said of a rename of `source` to `target` that was refused, `because` being why. That
/// comes before the names, since the status bar cuts a long line at its end. A folder is named
/// only when `target`'s is another one, where the file keeps its name.
fn rename_refusal(source: &Path, target: &Path, because: &str) -> String {
    let name = |path: &Path| {
        let name = path.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    };
    let from = name(source);
    match target.parent() {
        Some(folder) if source.parent() != Some(folder) => {
            format!("cannot move, {because}: {from} to {}", folder.display())
        }
        _ => format!("cannot rename, {because}: {from} to {}", name(target)),
    }
}

/// Why the system refused a rename, as far as the `kind` of its error says, with what to do
/// about it where waiting does not help.
fn rename_refused_because(kind: io::ErrorKind) -> &'static str {
    match kind {
        io::ErrorKind::CrossesDevices => {
            "because the two are on different drives, so move it there yourself"
        }
        io::ErrorKind::NotFound => "because it is no longer there",
        _ => "perhaps because another program has it open",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{names_in, scratch};

    #[test]
    fn the_temporary_beside_is_a_dot_file_of_the_target_s_name_and_the_process_id() {
        let path = Path::new("folder/teams_list.txt");
        let temporary = temporary_beside(path);
        assert_eq!(temporary.parent(), path.parent());
        let name = temporary.file_name().unwrap().to_string_lossy();
        assert_eq!(name, format!(".teams_list.txt-{}.tmp", std::process::id()));
        assert_eq!(temporary_beside(path), temporary, "one process, one name");
    }

    #[test]
    fn a_file_is_put_in_place_through_a_temporary_that_leaves_no_trace() {
        let temp = scratch("paths_replace_file");
        let root = temp.path();
        let path = root.join("the-file.txt");

        replace_file(&path, b"first").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"first");
        assert_eq!(names_in(root), ["the-file.txt"], "no temporary left");

        replace_file(&path, b"second").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"second");
        assert_eq!(names_in(root), ["the-file.txt"], "no temporary left");
    }

    #[test]
    fn a_target_that_cannot_be_replaced_is_an_error_naming_it_and_keeps_no_temporary() {
        let temp = scratch("paths_replace_file_blocked");
        let root = temp.path();
        // A folder in the file's place, with a file in it so no platform replaces it.
        let path = root.join("the-file.txt");
        fs::create_dir_all(path.join("kept")).unwrap();

        let error = replace_file(&path, b"text").unwrap_err();

        let chain = format!("{error:#}");
        assert!(
            chain.starts_with(&format!("cannot replace {}", path.display())),
            "{chain}"
        );
        assert!(path.join("kept").is_dir());
        assert_eq!(names_in(root), ["the-file.txt"], "no temporary left");
    }

    #[test]
    fn a_rename_onto_a_taken_name_is_refused_and_one_onto_a_free_name_is_made() {
        let temp = scratch("paths_rename_entry");
        let root = temp.path();
        let (faces, teams) = (root.join("4cc_40_faces.cpk"), root.join("4cc_41_teams.cpk"));
        fs::write(&faces, b"faces").unwrap();
        fs::write(&teams, b"teams").unwrap();

        let error = rename_entry(&faces, &teams).unwrap_err();

        assert_eq!(
            format!("{error:#}"),
            "cannot rename, because the new name is already taken: 4cc_40_faces.cpk to \
             4cc_41_teams.cpk"
        );
        assert_eq!(fs::read(&faces).unwrap(), b"faces");
        assert_eq!(fs::read(&teams).unwrap(), b"teams");

        fs::remove_file(&teams).unwrap();
        rename_entry(&faces, &teams).unwrap();
        assert_eq!(fs::read(&teams).unwrap(), b"faces");
        assert_eq!(names_in(root), ["4cc_41_teams.cpk"]);
    }

    #[test]
    fn a_move_across_drives_blames_the_drives_and_says_what_to_do() {
        let source = Path::new("exports/co Spring.zip");
        let target = Path::new("old_exports/co Spring.zip");
        for (kind, refusal) in [
            (
                io::ErrorKind::CrossesDevices,
                "cannot move, because the two are on different drives, so move it there \
                 yourself: co Spring.zip to old_exports",
            ),
            (
                io::ErrorKind::PermissionDenied,
                "cannot move, perhaps because another program has it open: co Spring.zip to \
                 old_exports",
            ),
        ] {
            assert_eq!(
                rename_refusal(source, target, rename_refused_because(kind)),
                refusal
            );
        }
    }

    #[test]
    fn a_rename_the_system_refuses_gives_the_likely_cause_and_the_system_s() {
        let temp = scratch("paths_rename_entry_refused");
        // Nothing at the source: a refusal every system gives.
        let source = temp.path().join("4cc_40_faces.cpk");
        let unused = temp.path().join("unused");
        for (target, refusal) in [
            (
                temp.path().join("4cc_41_teams.cpk"),
                "cannot rename, because it is no longer there: 4cc_40_faces.cpk to 4cc_41_teams.cpk"
                    .to_owned(),
            ),
            (
                unused.join("4cc_40_faces.cpk"),
                format!(
                    "cannot move, because it is no longer there: 4cc_40_faces.cpk to {}",
                    unused.display()
                ),
            ),
        ] {
            let error = rename_entry(&source, &target).unwrap_err();

            let system = error.root_cause().to_string();
            assert_eq!(format!("{error:#}"), format!("{refusal}: {system}"));
        }
    }

    #[test]
    fn a_face_goes_by_player_id_and_boots_and_gloves_by_four_digit_model_id() {
        assert_eq!(
            package_folder(ModelPackage::Face, PackageKey::Id(71405)),
            "Asset/model/character/face/real/71405/#Win"
        );
        assert_eq!(
            package_folder(ModelPackage::Boots, PackageKey::Id(625)),
            "Asset/model/character/boots/k0625/#Win"
        );
        assert_eq!(
            package_folder(ModelPackage::Gloves, PackageKey::Id(3745)),
            "Asset/model/character/glove/g3745/#Win"
        );
    }

    #[test]
    fn a_referee_s_packages_go_by_his_slot() {
        let referee = |slot| PackageKey::Referee(RefSlot::new(slot).unwrap());
        assert_eq!(
            package_folder(ModelPackage::Face, referee(1)),
            "Asset/model/character/face/real/referee001/#Win"
        );
        assert_eq!(
            package_folder(ModelPackage::Boots, referee(1)),
            "Asset/model/character/boots/k9901/#Win"
        );
        assert_eq!(
            package_folder(ModelPackage::Gloves, referee(1)),
            "Asset/model/character/glove/g9901/#Win"
        );
        assert_eq!(
            package_folder(ModelPackage::Face, referee(35)),
            "Asset/model/character/face/real/referee035/#Win"
        );
        assert_eq!(
            package_folder(ModelPackage::Boots, referee(35)),
            "Asset/model/character/boots/k9935/#Win"
        );
        assert_eq!(
            package_folder(ModelPackage::Gloves, referee(20)),
            "Asset/model/character/glove/g9920/#Win"
        );
    }

    #[test]
    fn a_player_s_textures_go_to_its_common_subfolder_and_a_shared_output_s_to_its_own() {
        let player = TextureHome::PlayerCommon {
            folder_name: "05 - A".to_owned(),
        };
        assert_eq!(
            player.directory(Engine::Fox, 714).of(""),
            "/Assets/pes16/model/character/common/714/05 - A/sourceimages/"
        );
        assert_eq!(
            player.texture(Engine::Fox, 714, "shirt"),
            "Asset/model/character/common/714/05 - A/sourceimages/#windx11/shirt.ftex"
        );
        // A subfolder's texture: at its directory below the folder, then `sourceimages`, which
        // a model names it in.
        assert_eq!(
            player.texture(Engine::Fox, 714, "jessie/shorts/shorts"),
            "Asset/model/character/common/714/05 - A/jessie/shorts/sourceimages/#windx11/shorts.ftex"
        );
        assert_eq!(
            player.directory(Engine::Fox, 714).of("jessie/shorts/"),
            "/Assets/pes16/model/character/common/714/05 - A/jessie/shorts/sourceimages/"
        );
        let boots = TextureHome::SharedOutput {
            package: ModelPackage::Boots,
            id: 644,
        };
        assert_eq!(
            boots.directory(Engine::Fox, 714).of(""),
            "/Assets/pes16/model/character/boots/k0644/"
        );
        assert_eq!(
            boots.texture(Engine::Fox, 714, "shirt"),
            "Asset/model/character/boots/k0644/#windx11/shirt.ftex"
        );
        let gloves = TextureHome::SharedOutput {
            package: ModelPackage::Gloves,
            id: 644,
        };
        assert_eq!(
            gloves.directory(Engine::Fox, 714).of(""),
            "/Assets/pes16/model/character/glove/g0644/"
        );
        assert_eq!(
            gloves.texture(Engine::Fox, 714, "grip"),
            "Asset/model/character/glove/g0644/#windx11/grip.ftex"
        );
    }

    #[test]
    fn a_pre_fox_player_s_textures_go_to_its_common_subfolder_under_character1_as_dds() {
        let player = TextureHome::PlayerCommon {
            folder_name: "05 - A".to_owned(),
        };
        assert_eq!(
            player.directory(Engine::PreFox, 714).of(""),
            "model/character/uniform/common/714/05 - A/"
        );
        assert_eq!(
            player.texture(Engine::PreFox, 714, "skin"),
            "common/character1/model/character/uniform/common/714/05 - A/skin.dds"
        );
        assert_eq!(
            player.texture(Engine::PreFox, 714, "jessie/skin"),
            "common/character1/model/character/uniform/common/714/05 - A/jessie/skin.dds"
        );
    }

    #[test]
    fn a_pre_fox_package_folder_goes_by_player_id_or_referee_slot_and_four_digit_model_id() {
        assert_eq!(
            pre_fox_package_folder(ModelPackage::Face, PackageKey::Id(71405)),
            "common/character0/model/character/face/real/71405"
        );
        assert_eq!(
            pre_fox_package_folder(
                ModelPackage::Face,
                PackageKey::Referee(RefSlot::new(3).unwrap())
            ),
            "common/character0/model/character/face/real/referee003"
        );
        assert_eq!(
            pre_fox_package_folder(ModelPackage::Boots, PackageKey::Id(644)),
            "common/character0/model/character/boots/k0644"
        );
        assert_eq!(
            pre_fox_package_folder(ModelPackage::Gloves, PackageKey::Id(644)),
            "common/character0/model/character/glove/g0644"
        );
    }

    #[test]
    fn a_pre_fox_shared_output_s_textures_sit_beside_its_models_named_from_its_folder() {
        let boots = TextureHome::SharedOutput {
            package: ModelPackage::Boots,
            id: 644,
        };
        assert_eq!(boots.directory(Engine::PreFox, 714).of(""), "./");
        assert_eq!(
            boots.texture(Engine::PreFox, 714, "crocs"),
            "common/character0/model/character/boots/k0644/crocs.dds"
        );
        let gloves = TextureHome::SharedOutput {
            package: ModelPackage::Gloves,
            id: 645,
        };
        assert_eq!(gloves.directory(Engine::PreFox, 714).of(""), "./");
        assert_eq!(
            gloves.texture(Engine::PreFox, 714, "grip"),
            "common/character0/model/character/glove/g0645/grip.dds"
        );
    }

    #[test]
    fn the_team_s_common_textures_sit_one_level_above_the_players_subfolders() {
        assert_eq!(
            common_texture_directory(Engine::Fox, 714),
            "/Assets/pes16/model/character/common/714/sourceimages/"
        );
        assert_eq!(
            common_texture(Engine::Fox, 714, "cloth"),
            "Asset/model/character/common/714/sourceimages/#windx11/cloth.ftex"
        );
        assert_eq!(
            common_home(Engine::Fox, 714).of(""),
            common_texture_directory(Engine::Fox, 714)
        );
        // A `Common/` subfolder's texture, its directory before `sourceimages/`.
        assert_eq!(
            common_home(Engine::Fox, 714).of("jessie/"),
            "/Assets/pes16/model/character/common/714/jessie/sourceimages/"
        );
        assert_eq!(
            common_texture(Engine::Fox, 714, "jessie/cloth"),
            "Asset/model/character/common/714/jessie/sourceimages/#windx11/cloth.ftex"
        );
    }

    #[test]
    fn the_team_s_pre_fox_common_output_holds_its_textures_models_and_mtl_files_under_character1() {
        assert_eq!(
            common_texture_directory(Engine::PreFox, 714),
            "model/character/uniform/common/714/"
        );
        assert_eq!(
            common_home(Engine::PreFox, 714).of(""),
            common_texture_directory(Engine::PreFox, 714)
        );
        assert_eq!(
            common_texture(Engine::PreFox, 714, "Cloth"),
            "common/character1/model/character/uniform/common/714/Cloth.dds"
        );
        assert_eq!(
            common_texture(Engine::PreFox, 714, "jessie/Cloth"),
            "common/character1/model/character/uniform/common/714/jessie/Cloth.dds"
        );
        assert_eq!(
            pre_fox_common_file(714, "oral_legs_win32.model"),
            "common/character1/model/character/uniform/common/714/oral_legs_win32.model"
        );
        assert_eq!(
            pre_fox_common_file(714, "Legs.mtl"),
            "common/character1/model/character/uniform/common/714/Legs.mtl"
        );
    }

    #[test]
    fn a_common_directory_s_subpath_is_its_segments_below_common() {
        let subpath = |folder: &str| common_subpath(&ScopePath::new(folder).unwrap());
        assert_eq!(subpath("Common"), "");
        assert_eq!(subpath("Common/refkit"), "refkit/");
        assert_eq!(subpath("Common/a/b"), "a/b/");
    }

    #[test]
    fn an_export_fmdl_s_short_common_directories_read_as_their_long_forms() {
        let common = FOX_COMMON_DIRECTORY;
        for (short, long) in [
            ("team_common_folder/", "team_folder/sourceimages/"),
            (
                "team_common_folder/Boots/",
                "team_folder/Boots/sourceimages/",
            ),
            ("TEAM_COMMON_FOLDER/kitN/", "team_folder/kitN/sourceimages/"),
            ("Team_Common_Folder/a/b/", "team_folder/a/b/sourceimages/"),
            ("common_folder/", "sourceimages/"),
            ("Common_Folder/", "sourceimages/"),
        ] {
            assert_eq!(
                export_fmdl_directory(short),
                format!("{common}{long}"),
                "{short}"
            );
        }
        for directory in [
            // A model-folder path, a long form, the game's kit texture folder, and
            // the spellings the deep pass refuses (`common_folder/` with a folder
            // after it, `common/`): all unchanged.
            "./",
            "team_folder/jessie/sourceimages/",
            &format!("{common}team_folder/jessie/sourceimages/"),
            "/Assets/pes16/model/character/uniform/texture/",
            "common_folder/jessie/",
            "common/team_folder/sourceimages/",
        ] {
            assert_eq!(export_fmdl_directory(directory), directory, "{directory}");
        }
    }

    #[test]
    fn a_kit_stand_in_s_file_name_gets_the_game_spelling_and_no_other_name_does() {
        for (name, game) in [
            ("team_kit.dds", "dummy_kit.dds"),
            ("team_gk_kit.dds", "dummy_gk_kit.dds"),
            ("team_kit_srm.dds", "dummy_kit_srm.dds"),
            ("team_gk_kit_back.dds", "dummy_gk_kit_back.dds"),
            // Letter cases fold; the stem is written lowercase, the extension kept.
            ("Team_Kit_Srm.dds", "dummy_kit_srm.dds"),
            ("TEAM_GK_KIT_Back.DDS", "dummy_gk_kit_back.DDS"),
            // An FMDL texture entry, which carries no extension.
            ("team_kit", "dummy_kit"),
            ("Team_GK_Kit", "dummy_gk_kit"),
        ] {
            assert_eq!(
                kit_stand_in_game_name(name),
                Some(game.to_owned()),
                "{name}"
            );
        }
        for name in [
            "team_kitten.dds",
            "team_kits.dds",
            "team_gk_kitten.dds",
            "dummy_kit.dds",
            "dummy_nrm.dds",
            "hair.dds",
        ] {
            assert_eq!(kit_stand_in_game_name(name), None, "{name}");
        }
    }

    #[test]
    fn the_old_spelling_of_a_kit_stand_in_is_only_dummy_kit_and_dummy_gk_kit() {
        for name in [
            "dummy_kit.dds",
            "dummy_gk_kit.dds",
            "dummy_kit_srm.dds",
            "Dummy_GK_Kit_Back",
            "DUMMY_KIT.DDS",
        ] {
            assert!(is_old_kit_stand_in(name), "{name}");
        }
        for name in [
            "dummy_kitten.dds",
            "dummy_gk_kitten.dds",
            "dummy_nrm.dds",
            "dummy_srm.dds",
            "dummy_bsm.dds",
            "dummy.dds",
            "team_kit.dds",
            "hair.dds",
        ] {
            assert!(!is_old_kit_stand_in(name), "{name}");
        }
    }

    #[test]
    fn a_kit_texture_is_an_ftex_on_fox_and_a_dds_under_character0_on_pre_fox() {
        assert_eq!(
            kit_texture(Engine::Fox, "u0714p1"),
            "Asset/model/character/uniform/texture/#windx11/u0714p1.ftex"
        );
        assert_eq!(
            kit_texture(Engine::Fox, "u0714g1_mask"),
            "Asset/model/character/uniform/texture/#windx11/u0714g1_mask.ftex"
        );
        assert_eq!(
            kit_texture(Engine::PreFox, "u0714p1"),
            "common/character0/model/character/uniform/texture/u0714p1.dds"
        );
        assert_eq!(
            kit_texture(Engine::PreFox, "u0714g1_mask"),
            "common/character0/model/character/uniform/texture/u0714g1_mask.dds"
        );
    }

    #[test]
    fn a_collar_goes_by_its_three_digit_id_among_the_nocloth_models() {
        assert_eq!(
            collar(Engine::Fox, 105),
            "Asset/model/character/uniform/nocloth/#Win/collar_105.fmdl"
        );
        assert_eq!(
            collar(Engine::Fox, 1),
            "Asset/model/character/uniform/nocloth/#Win/collar_001.fmdl"
        );
    }

    #[test]
    fn a_collar_is_an_fmdl_under_win_on_fox_and_a_model_under_character0_on_pre_fox() {
        assert_eq!(
            collar(Engine::Fox, 12),
            "Asset/model/character/uniform/nocloth/#Win/collar_012.fmdl"
        );
        assert_eq!(
            collar(Engine::PreFox, 12),
            "common/character0/model/character/uniform/nocloth/collar_012.model"
        );
    }

    #[test]
    fn the_marker_is_the_referees_collar_255_on_fox_and_the_template_prop_s_texture_on_pre_fox() {
        assert_eq!(
            referee_marker(Engine::Fox),
            "Asset/model/character/uniform/nocloth/#Win/referee_collar_255.fmdl"
        );
        assert_eq!(
            referee_marker(Engine::PreFox),
            "common/character1/model/character/parts/referee/incom_bsm.dds"
        );
    }

    #[test]
    fn a_logo_is_named_emblem_up_to_pes_2019_and_e_from_pes_2020_largest_first() {
        assert_eq!(
            logo(PesVersion::Pes19, 714),
            [
                "common/render/symbol/flag/emblem_0714_r_ll.png",
                "common/render/symbol/flag/emblem_0714_r_l.png",
                "common/render/symbol/flag/emblem_0714_r.png",
            ]
        );
        assert_eq!(
            logo(PesVersion::Pes20, 714),
            [
                "common/render/symbol/flag/e_000714_r_ll.png",
                "common/render/symbol/flag/e_000714_r_l.png",
                "common/render/symbol/flag/e_000714_r.png",
            ]
        );
        for version in [
            PesVersion::Pes15,
            PesVersion::Pes16,
            PesVersion::Pes17,
            PesVersion::Pes18,
        ] {
            assert_eq!(
                logo(version, 714),
                logo(PesVersion::Pes19, 714),
                "{version}"
            );
        }
        assert_eq!(logo(PesVersion::Pes21, 714), logo(PesVersion::Pes20, 714));
    }
}
