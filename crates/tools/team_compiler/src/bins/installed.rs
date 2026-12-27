//! The working bins taken from the installed CPKs
//! (`spec/team_compiler/pipeline.md` "Bins accumulation"): the bins the game would load from
//! the CPKs `download/DpFileList.bin` lists before the run's own. The game loads a compiled
//! CPK above them, so building on them keeps the cup's colors and kits for every team the run
//! does not compile. Each bin comes from the nearest of those CPKs that holds it, and from its
//! bundled base when none does or the walk cannot be made (no PES folder, no list, a list not
//! naming the run's CPK). In
//! multi-CPK mode the run's own CPK is the bins CPK, whose installed copy the walk opens
//! first and which supplies the working bins as the CPKs below it do, since both cups
//! played on one install write that one CPK. The output replacing it carries each
//! shared-IDs record the run plans none for (`WorkingBins::shared_ids`) and each loose kit
//! config the run neither replaces nor drops (`WorkingBins::carried_kit_configs`). In a normal
//! run the walk passes over the installed refs CPK when the run holds a refs export that is not
//! disabled, since the run replaces it. The same walk keeps every entry path of the
//! CPKs below the boundary, for the lookups of installed textures and portraits; the
//! bins CPK's own paths are not among them. `check` makes the same walk for the paths
//! and the records, reading no bin and no kit config ([`installed_paths`]). When a `Midcup`
//! export gives FPC values or a collar, it makes `compile`'s walk too ([`working_bins`]), for the
//! findings on the installed kit configs. On PES 15-17 that walk also gathers the loose kit
//! configs a `Midcup` export's edits start from (`WorkingBins::loose_kit_configs`).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs::{self, File};
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};

use anyhow::Context;
use cpk::CpkArchive;
use pes_version::{Engine, PesVersion};
use pipeline::CpkStem;
use studio_core::{Disposition, Message, Scope};
use uniparam::UniformParameter;

use super::shared_ids::SharedIds;
use super::{TeamColorBin, UniColorBin, WorkingBins};
use crate::kit_variants::kit_lookup_keys;
use crate::messages::{Code, deploy_message, tool_message};
use crate::output::deploy;
use crate::paths;
use crate::templates::Templates;

/// A file of the walk that cannot be read: `installed_bin_unreadable`'s context.
#[derive(Debug)]
pub(crate) struct Unreadable {
    /// The file: the installed `DpFileList.bin`, or the listed CPK.
    pub(crate) path: PathBuf,
    /// What failed, the CPK's bin named when it was one of them.
    pub(crate) error: anyhow::Error,
}

/// The entries of the CPKs the installed `DpFileList.bin` lists before the run's, for the
/// lookups of installed textures and portraits: a midcup export's models may name textures
/// an earlier CPK holds, and a midcup player with no portrait in the export may have one in
/// an earlier CPK.
#[derive(Debug, PartialEq)]
pub(crate) enum InstalledPaths {
    /// The lookup cannot be made: no PES folder, no `DpFileList.bin`, or a list that does not
    /// name the run's CPK, so nothing is known to come before it.
    Unknown,
    /// What the walk took from those CPKs.
    Known(WalkedCpks),
}

/// What the walk of the installed CPKs listed before the run's took
/// (`InstalledPaths::Known`).
#[derive(Debug, Default, PartialEq)]
pub(crate) struct WalkedCpks {
    /// Every entry path of those CPKs, folded (`vtree::fold_name`).
    pub(crate) paths: HashSet<String>,
    /// Each team's shared-IDs record (`unlimited-tool-works/shared_ids/<team_id>.toml`), from the
    /// topmost CPK holding one, the bins CPK itself first in multi-CPK mode. A `Midcup` export
    /// keeps the shared IDs the team already has.
    pub(crate) shared_ids: BTreeMap<u16, SharedIds>,
}

#[cfg(test)]
impl From<HashSet<String>> for WalkedCpks {
    /// The paths alone: no record is read from a set built by hand.
    fn from(paths: HashSet<String>) -> WalkedCpks {
        WalkedCpks {
            paths,
            shared_ids: BTreeMap::new(),
        }
    }
}

impl InstalledPaths {
    /// Whether the entry `path` (folded, `vtree::fold_name`) is one the installed CPKs
    /// listed before the run's hold; `false` when the lookup cannot be made.
    pub(crate) fn holds(&self, path: &str) -> bool {
        match self {
            InstalledPaths::Unknown => false,
            InstalledPaths::Known(walked) => walked.paths.contains(&vtree::fold_name(path)),
        }
    }

    /// The paths below `Common/` without their extensions, folded (`hair`, `jessie/hair`), of
    /// the textures these CPKs hold in team `team_id`'s Common output for a target of `engine`
    /// (`paths::common_texture`, read back), each under its lookup keys (`kit_lookup_keys`,
    /// which reads the folded spelling's token: a `kit1` copy supplies its set's `kitn`
    /// reference). Empty when the lookup cannot be made.
    ///
    /// On Fox these are the ones a texture `.common` link at any depth may name instead of a
    /// file in the export's `Common/`. A player's own textures sit in a folder below the team's
    /// Common one, under the same head, and a link may name them too.
    ///
    /// On pre-Fox these are the stems a `.mtl`'s Common path may name, a subfolder's included. A
    /// player's own texture packs at the same path a `Common/` subfolder's of that name would,
    /// and a path naming it is found the same way.
    pub(crate) fn common_texture_stems(&self, engine: Engine, team_id: u16) -> BTreeSet<String> {
        let paths = match self {
            InstalledPaths::Unknown => return BTreeSet::new(),
            InstalledPaths::Known(walked) => &walked.paths,
        };
        // The path of the empty `below`, cut at the stem, gives the folded head and tail
        // every Common texture path of the team has.
        let empty = vtree::fold_name(&paths::common_texture(engine, team_id, ""));
        match engine {
            Engine::Fox => {
                // `<below>` reads back as `<dir>sourceimages/#windx11/<name>.ftex`: the
                // directory before `sourceimages/`, then the name.
                let head = empty
                    .strip_suffix("sourceimages/#windx11/.ftex")
                    .expect("a Fox Common texture path names its platform folder");
                paths
                    .iter()
                    .filter_map(|path| {
                        let below = path.strip_prefix(head)?;
                        let (directory, name) = below.split_once("sourceimages/#windx11/")?;
                        let name = name.strip_suffix(".ftex")?;
                        (!name.contains('/')).then(|| format!("{directory}{name}"))
                    })
                    .flat_map(|below| kit_lookup_keys(&below))
                    .collect()
            }
            Engine::PreFox => {
                let prefix = empty
                    .strip_suffix(".dds")
                    .expect("a pre-Fox Common texture path ends with the stem and `.dds`");
                // A player's own textures sit in a folder below the team's Common one
                // (`TextureHome::texture`), under the same head: a stem holding a `/` is one
                // of them or a `Common/` subfolder's, the same path either way.
                paths
                    .iter()
                    .filter_map(|path| path.strip_prefix(prefix)?.strip_suffix(".dds"))
                    .flat_map(kit_lookup_keys)
                    .collect()
            }
        }
    }

    /// Team `team_id`'s shared-IDs record, the topmost the walk found; `None` when no CPK
    /// holds one or no walk was made.
    pub(crate) fn shared_ids(&self, team_id: u16) -> Option<&SharedIds> {
        match self {
            InstalledPaths::Unknown => None,
            InstalledPaths::Known(walked) => walked.shared_ids.get(&team_id),
        }
    }
}

/// How far the walk got.
enum Walk {
    /// Nothing was walked: the PES folder is not a folder, or its list does not name the run's
    /// CPK, so nothing is known to come before it.
    NotMade,
    /// The PES folder has no list, which should be at this path.
    NoList(PathBuf),
    /// Every CPK listed before the run's was opened; every entry path they hold, folded.
    Walked(HashSet<String>),
}

/// A working bin the walk looks for.
#[derive(Debug, Clone, Copy)]
enum Bin {
    TeamColor,
    UniColor,
    UniformParameter,
}

impl Bin {
    /// The bin's path in a CPK.
    fn path(self) -> &'static str {
        match self {
            Bin::TeamColor => paths::TEAM_COLOR,
            Bin::UniColor => paths::UNI_COLOR,
            Bin::UniformParameter => paths::UNIFORM_PARAMETER,
        }
    }

    /// The bin's file name, as `bin_source` names it.
    fn name(self) -> &'static str {
        match self {
            Bin::TeamColor => "TeamColor.bin",
            Bin::UniColor => "UniColor.bin",
            Bin::UniformParameter => "UniformParameter.bin",
        }
    }

    /// Parses `bytes`, unwrapped, as the bin and puts it in `bins` in place of the one there.
    fn set(self, bins: &mut WorkingBins, bytes: Vec<u8>) -> anyhow::Result<()> {
        match self {
            Bin::TeamColor => bins.team_color = TeamColorBin::read(bytes)?,
            Bin::UniColor => bins.uni_color = UniColorBin::read(bytes)?,
            Bin::UniformParameter => bins.uniform_parameter = Some(UniformParameter::read(&bytes)?),
        }
        Ok(())
    }
}

/// One bin the walk looks for, and what it found.
struct Wanted {
    bin: Bin,
    /// The listed file name of the CPK the bin came from, once a CPK supplied it.
    found: Option<String>,
}

/// The bins a run compiling `cpk_stem` for `version` builds on, taken from the installed
/// CPKs of the PES folder `pes_folder`, passing over the refs CPK `refs`, given when the
/// run holds a refs export that is not disabled. A bin none of them holds comes from its
/// bundled base in the run's `templates`. Also returned: the entry paths of the CPKs below
/// the boundary (not the bins CPK's own), each team's shared-IDs record
/// (`take_shared_ids`), and the findings: a `bin_source` per bin found or bundled, and
/// `dpfilelist_missing` when the folder has no list (an Error when the run `deploys`, a
/// Warning when not). `multicpk` is the run writing the parts layout: `cpk_stem` is then
/// the bins CPK's stem and the walk starts at the installed CPK of its name itself, so the
/// bins, each team's shared-IDs record and each loose kit config it holds that the run
/// neither replaces nor drops come through to the output replacing it
/// (`WorkingBins::shared_ids`, `WorkingBins::carried_kit_configs`), and, on PES 15-17, its
/// loose kit configs are the ones a `Midcup` export's edits start from. A list, a CPK or a
/// bin that cannot be read is the error: the run stops rather than build on an older copy.
pub(crate) fn working_bins(
    pes_folder: &Path,
    cpk_stem: &CpkStem,
    refs: Option<&CpkStem>,
    multicpk: bool,
    version: PesVersion,
    deploys: bool,
    templates: &Templates,
) -> Result<(WorkingBins, InstalledPaths, Vec<Message>), Unreadable> {
    let mut looked_for = vec![Bin::TeamColor, Bin::UniColor];
    // Only the Fox versions have the bin, and so a bundled base for it.
    if templates.uniform_parameter_base(version).is_some() {
        looked_for.push(Bin::UniformParameter);
    }
    let mut wanted: Vec<Wanted> = looked_for
        .into_iter()
        .map(|bin| Wanted { bin, found: None })
        .collect();
    // Only on PES 15-17 do a `Midcup` export's edits start from the loose kit configs; on
    // Fox they start from `UniformParameter.bin`'s entries.
    let gathers_loose_kit_configs = match version.engine() {
        Engine::Fox => false,
        Engine::PreFox => true,
    };
    let mut messages = Vec::new();
    let mut bins = WorkingBins::bundled(version, templates);
    let mut shared_ids = BTreeMap::new();
    // The boundary CPK's listed name, which no CPK listed before it has: its records alone
    // are carried into `bins.shared_ids` for the output that replaces it, kept apart from
    // the merged map because a lower CPK's records must not be: that CPK is compiled again
    // with its own newer ones.
    let boundary = deploy::cpk_file_name(cpk_stem);
    let walked = walk(pes_folder, cpk_stem, refs, multicpk, |cpk, name| {
        take_bins(cpk, name, &mut wanted, &mut bins)?;
        // The boundary CPK is walked first, so what it holds alone is what is carried:
        // its loose kit configs on every version, its shared-IDs records once taken.
        let at_boundary = name == boundary;
        if at_boundary || gathers_loose_kit_configs {
            take_loose_kit_configs(
                cpk,
                gathers_loose_kit_configs.then_some(&mut bins.loose_kit_configs),
                at_boundary.then_some(&mut bins.carried_kit_configs),
            )?;
        }
        take_shared_ids(cpk, &mut shared_ids)?;
        if at_boundary {
            bins.shared_ids = shared_ids.clone();
        }
        Ok(())
    })?;
    let installed = match walked {
        Walk::NotMade => InstalledPaths::Unknown,
        Walk::NoList(list) => {
            messages.push(deploy_message(
                Code::DpfilelistMissing,
                Scope::Run,
                Disposition::Keep,
                vec![("path", list.display().to_string())],
                deploys,
            ));
            InstalledPaths::Unknown
        }
        Walk::Walked(paths) => InstalledPaths::Known(WalkedCpks { paths, shared_ids }),
    };
    for Wanted { bin, found } in wanted {
        let cpk = found.unwrap_or_else(|| "bundled".to_owned());
        messages.push(tool_message(
            Code::BinSource,
            Scope::Run,
            Disposition::Keep,
            vec![("bin", bin.name().to_owned()), ("cpk", cpk)],
        ));
    }
    Ok((bins, installed, messages))
}

/// The entry paths of the installed CPKs listed before `cpk_name`'s but the refs CPK
/// `refs_name`, when given, and each team's shared-IDs record, for `check`'s texture links,
/// installed portraits and shared-ID findings. This walk reads each CPK's table of contents and
/// no working bin. `compile` makes the same walk, so the two commands see the same installed
/// textures, portraits and shared-ID records.
/// `multicpk` is the run writing the parts layout: the record of the bins CPK `cpk_name`
/// itself is then read first, as `compile`'s is. `check` reports nothing about the walk: a
/// name that is no valid CPK name, a missing list, or a list, CPK or record that cannot be
/// read gives `Unknown`, and `compile` reports them.
pub(crate) fn installed_paths(
    pes_folder: &Path,
    cpk_name: &str,
    refs_name: Option<&str>,
    multicpk: bool,
) -> InstalledPaths {
    let named = CpkStem::new(cpk_name).and_then(|cpk_stem| {
        let refs = refs_name.map(CpkStem::new).transpose()?;
        Ok((cpk_stem, refs))
    });
    let (cpk_stem, refs) = match named {
        Ok(named) => named,
        Err(error) => {
            log::debug!("no installed CPK looked in: {cpk_name:?}, {refs_name:?}: {error}");
            return InstalledPaths::Unknown;
        }
    };
    let mut shared_ids = BTreeMap::new();
    match walk(pes_folder, &cpk_stem, refs.as_ref(), multicpk, |cpk, _| {
        take_shared_ids(cpk, &mut shared_ids)
    }) {
        Ok(Walk::Walked(paths)) => InstalledPaths::Known(WalkedCpks { paths, shared_ids }),
        Ok(Walk::NotMade | Walk::NoList(_)) => InstalledPaths::Unknown,
        Err(unreadable) => {
            log::debug!(
                "no installed CPK looked in: {}: {:#}",
                unreadable.path.display(),
                unreadable.error
            );
            InstalledPaths::Unknown
        }
    }
}

/// An installed CPK, opened on its file.
type InstalledCpk = CpkArchive<BufReader<File>>;

/// Walks every CPK `pes_folder`'s `download/DpFileList.bin` lists before `cpk_stem`'s, nearest
/// first, keeping every entry path of each, folded, and calling `take` on each with its listed
/// name: the lookups of installed textures and portraits need every path, so the walk does
/// not stop once the bins are found. With `from_boundary` (a multi-CPK run, whose boundary is
/// the bins CPK), the boundary CPK itself is walked first; its paths are not kept for the
/// lookups, since it is not listed before the run's. A listed CPK with no file is passed over,
/// and so is the refs CPK `refs` when given;
/// one that cannot be opened, or that `take` fails on, is the error, naming that CPK.
fn walk(
    pes_folder: &Path,
    cpk_stem: &CpkStem,
    refs: Option<&CpkStem>,
    from_boundary: bool,
    mut take: impl FnMut(&mut InstalledCpk, &str) -> anyhow::Result<()>,
) -> Result<Walk, Unreadable> {
    if !pes_folder.is_dir() {
        return Ok(Walk::NotMade);
    }
    let download = pes_folder.join("download");
    let list_path = download.join("DpFileList.bin");
    let Some(list) = read_list(&list_path)? else {
        return Ok(Walk::NoList(list_path));
    };
    let own = deploy::cpk_file_name(cpk_stem);
    let Some(position) = list.iter().position(|name| *name == own) else {
        return Ok(Walk::NotMade);
    };
    let refs = refs.map(deploy::cpk_file_name);
    let mut paths = HashSet::new();
    if from_boundary {
        let path = download.join(&own);
        if let Some(mut cpk) = open_cpk(&path)? {
            take(&mut cpk, &own).map_err(|error| Unreadable { path, error })?;
        }
    }
    for name in list[..position].iter().rev() {
        // The run replaces the installed refs CPK, so nothing in it is built on or looked up:
        // a refs export's texture link is not satisfied by the referees it replaces.
        if refs.as_ref() == Some(name) {
            continue;
        }
        let path = download.join(name);
        let Some(mut cpk) = open_cpk(&path)? else {
            continue;
        };
        paths.extend(
            cpk.entries()
                .iter()
                .map(|entry| vtree::fold_name(&entry.path)),
        );
        take(&mut cpk, name).map_err(|error| Unreadable { path, error })?;
    }
    Ok(Walk::Walked(paths))
}

/// The CPK names the list at `path` gives, in load order; `None` when there is no file.
pub(crate) fn read_list(path: &Path) -> Result<Option<Vec<String>>, Unreadable> {
    let unreadable = |error: anyhow::Error| Unreadable {
        path: path.to_owned(),
        error,
    };
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(unreadable(error.into())),
    };
    cpk::dp_file_list::read(&bytes)
        .map(Some)
        .map_err(|error| unreadable(error.into()))
}

/// The CPK at `path`, opened; `None` when there is no file.
fn open_cpk(path: &Path) -> Result<Option<InstalledCpk>, Unreadable> {
    let unreadable = |error: anyhow::Error| Unreadable {
        path: path.to_owned(),
        error,
    };
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(unreadable(error.into())),
    };
    CpkArchive::open(BufReader::new(file))
        .context("cannot read the CPK")
        .map(Some)
        .map_err(unreadable)
}

/// Takes into `bins` from `cpk`, listed as `name` in the walk, each of `wanted`
/// not found yet that it holds, unwrapped when the bin is WESYS-compressed, and parsed: a bin
/// that does not parse as its format is as unreadable as one that cannot be read, found here
/// rather than when the CPK is finished after every export was processed.
fn take_bins(
    cpk: &mut InstalledCpk,
    name: &str,
    wanted: &mut [Wanted],
    bins: &mut WorkingBins,
) -> anyhow::Result<()> {
    for wanted in wanted.iter_mut().filter(|wanted| wanted.found.is_none()) {
        let path_in_cpk = wanted.bin.path();
        let Some(entry) = cpk.entries().iter().find(|entry| entry.path == path_in_cpk) else {
            continue;
        };
        let entry = entry.clone();
        let bytes = cpk
            .read(&entry)
            .with_context(|| format!("cannot read {path_in_cpk}"))?;
        let bytes = wezlib::decompress_if_wrapped(&bytes)
            .with_context(|| format!("cannot decompress {path_in_cpk}"))?
            .into_owned();
        wanted
            .bin
            .set(bins, bytes)
            .with_context(|| format!("cannot read {path_in_cpk}"))?;
        wanted.found = Some(name.to_owned());
    }
    Ok(())
}

/// Takes into `loose`, by entry name, and `carried`, by team ID and entry name, each loose
/// kit config `cpk` holds that the map does not have yet, a config read once serving both,
/// unwrapped when it is WESYS-compressed: the walk goes nearest CPK first, so the copy kept
/// is the one the game loads. `loose` is given on PES 15-17 alone, whose kit configs are
/// loose files; `carried` at the boundary CPK alone, in multi-CPK mode, on every version.
/// A config is not parsed here; one that does not decode is reported only if an edit needs
/// it (`kit_configs::loose_kit_configs`).
fn take_loose_kit_configs(
    cpk: &mut InstalledCpk,
    mut loose: Option<&mut BTreeMap<String, Vec<u8>>>,
    mut carried: Option<&mut BTreeMap<(u16, String), Vec<u8>>>,
) -> anyhow::Result<()> {
    let new: Vec<_> = cpk
        .entries()
        .iter()
        .filter_map(|entry| {
            let (team, name) = loose_kit_config_name(&entry.path)?;
            let wanted = loose
                .as_ref()
                .is_some_and(|loose| !loose.contains_key(name))
                || carried
                    .as_ref()
                    .is_some_and(|carried| !carried.contains_key(&(team, name.to_owned())));
            wanted.then(|| ((team, name.to_owned()), entry.clone()))
        })
        .collect();
    for ((team, name), entry) in new {
        let path_in_cpk = &entry.path;
        let bytes = cpk
            .read(&entry)
            .with_context(|| format!("cannot read {path_in_cpk}"))?;
        let bytes = wezlib::decompress_if_wrapped(&bytes)
            .with_context(|| format!("cannot decompress {path_in_cpk}"))?
            .into_owned();
        if let Some(carried) = carried.as_deref_mut() {
            carried
                .entry((team, name.clone()))
                .or_insert_with(|| bytes.clone());
        }
        if let Some(loose) = loose.as_deref_mut() {
            loose.entry(name).or_insert(bytes);
        }
    }
    Ok(())
}

/// Takes into `records` each team's shared-IDs record `cpk` holds that is not there yet,
/// unwrapped when it is WESYS-compressed and parsed: the walk goes nearest CPK first, so the
/// record kept is the topmost. A record that does not parse is as unreadable as a bin that
/// does not, found here rather than when the CPK is finished.
fn take_shared_ids(
    cpk: &mut InstalledCpk,
    records: &mut BTreeMap<u16, SharedIds>,
) -> anyhow::Result<()> {
    let new: Vec<_> = cpk
        .entries()
        .iter()
        .filter_map(|entry| {
            let team = paths::shared_ids_team(&entry.path)?;
            (!records.contains_key(&team)).then(|| (team, entry.clone()))
        })
        .collect();
    for (team, entry) in new {
        let path_in_cpk = &entry.path;
        let bytes = cpk
            .read(&entry)
            .with_context(|| format!("cannot read {path_in_cpk}"))?;
        let bytes = wezlib::decompress_if_wrapped(&bytes)
            .with_context(|| format!("cannot decompress {path_in_cpk}"))?
            .into_owned();
        let record =
            SharedIds::read(&bytes).with_context(|| format!("cannot read {path_in_cpk}"))?;
        records.insert(team, record);
    }
    Ok(())
}

/// The team ID and entry name of the loose kit config at `path` in a CPK, a `.bin` in a
/// team's folder under `paths::TEAM_KIT_CONFIGS` (`paths::kit_config`); `None` for any other
/// path, the referee kit configs' folder and the bins beside the team folders among them.
fn loose_kit_config_name(path: &str) -> Option<(u16, &str)> {
    let (team_id, name) = path
        .strip_prefix(paths::TEAM_KIT_CONFIGS)?
        .split_once('/')?;
    let is_team_folder = team_id.bytes().all(|byte| byte.is_ascii_digit());
    if !(is_team_folder && name.ends_with(".bin") && !name.contains('/')) {
        return None;
    }
    Some((team_id.parse().ok()?, name))
}

#[cfg(test)]
mod tests {
    use cpk::CpkWriter;
    use studio_core::Severity;

    use super::*;
    use crate::testing::{dpfilelist, scratch};

    /// The stem of the run's CPK in every test: `4cc_99_test`.
    fn stem() -> CpkStem {
        CpkStem::new("4cc_99_test").unwrap()
    }

    /// Writes `download/DpFileList.bin` listing `names` in the PES folder `pes`.
    fn install_list(pes: &Path, names: &[&str]) {
        fs::create_dir_all(pes.join("download")).unwrap();
        fs::write(pes.join("download/DpFileList.bin"), dpfilelist(names)).unwrap();
    }

    /// Writes the CPK `download/<name>` holding `entries` (CPK path, bytes) in the PES folder
    /// `pes`.
    fn install_cpk(pes: &Path, name: &str, entries: &[(&str, &[u8])]) {
        let file = File::create(pes.join("download").join(name)).unwrap();
        let mut cpk = CpkWriter::new(file, "test").unwrap();
        for (path, bytes) in entries {
            cpk.add(path, bytes, None).unwrap();
        }
        cpk.finish().unwrap();
    }

    /// The `bin_source` finding naming `bin` and `cpk`.
    fn source(bin: &str, cpk: &str) -> Message {
        tool_message(
            Code::BinSource,
            Scope::Run,
            Disposition::Keep,
            vec![("bin", bin.to_owned()), ("cpk", cpk.to_owned())],
        )
    }

    /// The three `bin_source` findings of a PES 21 run built on the bundled bases.
    fn all_bundled() -> [Message; 3] {
        [
            source("TeamColor.bin", "bundled"),
            source("UniColor.bin", "bundled"),
            source("UniformParameter.bin", "bundled"),
        ]
    }

    /// Asserts that `bins` are the bundled bases of `version`.
    fn assert_bundled(bins: &WorkingBins, version: PesVersion) {
        let bundled = WorkingBins::bundled(version, &Templates::embedded());
        assert!(
            bins.team_color == bundled.team_color,
            "TeamColor.bin bundled"
        );
        assert!(bins.uni_color == bundled.uni_color, "UniColor.bin bundled");
        assert!(
            written(bins) == written(&bundled),
            "UniformParameter.bin bundled"
        );
    }

    /// `bins`' `UniformParameter.bin` as it would be written.
    fn written(bins: &WorkingBins) -> Option<Vec<u8>> {
        bins.uniform_parameter.as_ref().map(UniformParameter::write)
    }

    /// A `TeamColor.bin` of team 100's one record, its colors all `color`.
    fn team_color_bin(color: u8) -> Vec<u8> {
        let mut bytes = vec![0x64, 0x00, 0x04, 0x00];
        bytes.extend([color; 12]);
        bytes
    }

    /// A `UniColor.bin` of team 100's one record holding the one kit 0, its colors all `color`.
    fn uni_color_bin(color: u8) -> Vec<u8> {
        let mut bytes = vec![0x64, 0x00, 0x00, 0x00, 0x01];
        bytes.extend([0x00, 0x03, color, color, color, color, color, color]);
        for _ in 1..10 {
            bytes.extend([0xff, 0, 0, 0, 0, 0, 0, 0]);
        }
        bytes
    }

    /// A `UniformParameter.bin` holding the one entry `name`.
    fn uniform_parameter_bin(name: &str) -> Vec<u8> {
        let mut bin = UniformParameter::new();
        bin.insert(name.to_owned(), vec![7; 120]).unwrap();
        bin.write()
    }

    /// The three working bins, distinct per CPK: `mark` colors the bins' records.
    fn three_bins(mark: u8) -> [(&'static str, Vec<u8>); 3] {
        [
            (paths::TEAM_COLOR, team_color_bin(mark)),
            (paths::UNI_COLOR, uni_color_bin(mark)),
            (
                paths::UNIFORM_PARAMETER,
                uniform_parameter_bin(&format!("configs of {mark:02x}")),
            ),
        ]
    }

    #[test]
    fn with_no_pes_folder_every_bin_is_bundled() {
        let temp = scratch("installed_no_pes");
        let pes = temp.path().join("PES");

        let (bins, _, messages) = working_bins(
            &pes,
            &stem(),
            None,
            false,
            PesVersion::Pes21,
            true,
            &Templates::embedded(),
        )
        .unwrap();
        assert_bundled(&bins, PesVersion::Pes21);
        assert_eq!(messages, all_bundled());

        let (bins, _, messages) = working_bins(
            &pes,
            &stem(),
            None,
            false,
            PesVersion::Pes17,
            true,
            &Templates::embedded(),
        )
        .unwrap();
        assert_bundled(&bins, PesVersion::Pes17);
        assert!(bins.uniform_parameter.is_none());
        assert_eq!(messages, all_bundled()[..2]);
    }

    #[test]
    fn a_missing_list_is_an_error_when_the_run_deploys_and_a_warning_when_not() {
        let temp = scratch("installed_no_list");
        let pes = temp.path();
        let list = pes.join("download").join("DpFileList.bin");
        for (deploys, severity) in [(true, Severity::Error), (false, Severity::Warning)] {
            let (bins, _, messages) = working_bins(
                pes,
                &stem(),
                None,
                false,
                PesVersion::Pes21,
                deploys,
                &Templates::embedded(),
            )
            .unwrap();
            assert_bundled(&bins, PesVersion::Pes21);
            let missing = deploy_message(
                Code::DpfilelistMissing,
                Scope::Run,
                Disposition::Keep,
                vec![("path", list.display().to_string())],
                deploys,
            );
            assert_eq!(missing.severity, severity);
            let mut expected = vec![missing];
            expected.extend(all_bundled());
            assert_eq!(messages, expected, "deploys: {deploys}");
        }
    }

    #[test]
    fn a_list_not_naming_the_run_s_cpk_gives_the_bundled_bins() {
        let temp = scratch("installed_unlisted");
        let pes = temp.path();
        install_list(pes, &["4cc_08_bins.cpk", "4cc_61_midcup.cpk"]);
        install_cpk(pes, "4cc_61_midcup.cpk", &[(paths::UNI_COLOR, b"midcup")]);

        let (bins, _, messages) = working_bins(
            pes,
            &stem(),
            None,
            false,
            PesVersion::Pes21,
            true,
            &Templates::embedded(),
        )
        .unwrap();
        assert_bundled(&bins, PesVersion::Pes21);
        assert_eq!(messages, all_bundled());
    }

    #[test]
    fn the_installed_paths_are_every_entry_of_each_cpk_listed_before_the_run_s_own() {
        let temp = scratch("installed_paths");
        let pes = temp.path();
        install_list(
            pes,
            &[
                "4cc_08_bins.cpk",
                "4cc_61_midcup.cpk",
                "4cc_99_test.cpk",
                "4cc_63_midcup.cpk",
            ],
        );
        let hair = paths::common_texture(Engine::Fox, 714, "Hair");
        install_cpk(pes, "4cc_08_bins.cpk", &[(&hair, b"farther")]);
        // The nearer CPK holds every bin the walk looks for: the walk still opens the farther.
        let bins_61: [(&str, &[u8]); 3] = [
            (paths::TEAM_COLOR, &team_color_bin(61)),
            (paths::UNI_COLOR, &uni_color_bin(61)),
            (paths::UNIFORM_PARAMETER, &uniform_parameter_bin("61")),
        ];
        install_cpk(pes, "4cc_61_midcup.cpk", &bins_61);
        let after = paths::common_texture(Engine::Fox, 714, "after");
        install_cpk(pes, "4cc_63_midcup.cpk", &[(&after, b"after")]);

        let (_, installed, messages) = working_bins(
            pes,
            &stem(),
            None,
            false,
            PesVersion::Pes21,
            true,
            &Templates::embedded(),
        )
        .unwrap();
        let every_bin = ["TeamColor.bin", "UniColor.bin", "UniformParameter.bin"];
        assert_eq!(
            messages,
            every_bin.map(|bin| source(bin, "4cc_61_midcup.cpk")),
            "every bin from the nearer CPK"
        );
        let mut expected: HashSet<String> = bins_61
            .iter()
            .map(|(path, _)| vtree::fold_name(path))
            .collect();
        expected.insert(vtree::fold_name(&hair));
        assert_eq!(installed, InstalledPaths::Known(WalkedCpks::from(expected)));
        let stems = installed.common_texture_stems(Engine::Fox, 714);
        assert!(stems.contains("hair"), "Hair.ftex installed, hair asked");
        assert!(!stems.contains("after"), "listed after the run's");
    }

    #[test]
    fn the_lookup_cannot_be_made_with_no_pes_folder_no_list_or_a_list_not_naming_the_run_s_cpk() {
        let temp = scratch("installed_paths_unknown");
        let pes = temp.path();
        let walk = |pes: &Path| {
            working_bins(
                pes,
                &stem(),
                None,
                false,
                PesVersion::Pes21,
                false,
                &Templates::embedded(),
            )
            .unwrap()
            .1
        };
        let hair = paths::common_texture(Engine::Fox, 714, "hair");

        let installed = walk(&pes.join("PES"));
        assert_eq!(installed, InstalledPaths::Unknown, "no PES folder");
        assert!(installed.common_texture_stems(Engine::Fox, 714).is_empty());
        assert_eq!(walk(pes), InstalledPaths::Unknown, "no list");
        install_list(pes, &["4cc_08_bins.cpk"]);
        install_cpk(pes, "4cc_08_bins.cpk", &[(&hair, b"hair")]);
        assert_eq!(
            walk(pes),
            InstalledPaths::Unknown,
            "the run's CPK not listed"
        );
        // Listed first, the run's CPK has nothing before it: the lookup is made and finds
        // nothing.
        install_list(pes, &["4cc_99_test.cpk", "4cc_08_bins.cpk"]);
        let installed = walk(pes);
        assert_eq!(
            installed,
            InstalledPaths::Known(WalkedCpks::from(HashSet::new()))
        );
        assert!(installed.common_texture_stems(Engine::Fox, 714).is_empty());
    }

    #[test]
    fn the_common_texture_stems_are_the_team_s_own_common_output_s_folded() {
        let installed = InstalledPaths::Known(WalkedCpks::from(
            [
                paths::common_texture(Engine::Fox, 714, "Hair"),
                paths::common_texture(Engine::Fox, 714, "jessie/Pants"),
                paths::common_texture(Engine::Fox, 702, "skin"),
                // The team's Common folder, outside `sourceimages/#windx11/`.
                "Asset/model/character/common/714/sourceimages/cloth.ftex".to_owned(),
                // A player's own common subfolder, which a link may name as well.
                "Asset/model/character/common/714/05 - A/sourceimages/#windx11/shirt.ftex"
                    .to_owned(),
            ]
            .iter()
            .map(|path| vtree::fold_name(path))
            .collect::<HashSet<String>>(),
        ));
        assert_eq!(
            installed.common_texture_stems(Engine::Fox, 714),
            BTreeSet::from([
                "hair".to_owned(),
                "jessie/pants".to_owned(),
                "05 - a/shirt".to_owned()
            ])
        );
        assert_eq!(
            installed.common_texture_stems(Engine::Fox, 702),
            BTreeSet::from(["skin".to_owned()])
        );
        assert_eq!(
            InstalledPaths::Unknown.common_texture_stems(Engine::Fox, 714),
            BTreeSet::new()
        );
    }

    #[test]
    fn the_pre_fox_common_texture_stems_are_the_team_s_own_common_dds_files_folded() {
        let installed = InstalledPaths::Known(WalkedCpks::from(
            [
                paths::common_texture(Engine::PreFox, 714, "Hair"),
                paths::common_texture(Engine::PreFox, 702, "skin"),
                // A `Common/` subfolder's texture, which a `.mtl`'s Common path may name.
                paths::common_texture(Engine::PreFox, 714, "jessie/hair"),
                // The team's Fox Common texture, which a pre-Fox target does not read.
                paths::common_texture(Engine::Fox, 714, "cloth"),
                // A Common `.mtl`, beside the textures.
                paths::pre_fox_common_file(714, "hat.mtl"),
                // A player's own texture, in his folder below the team's Common one, which
                // packs at the same path a `Common/` subfolder's of that name would.
                "common/character1/model/character/uniform/common/714/05 - A/shirt.dds".to_owned(),
            ]
            .iter()
            .map(|path| vtree::fold_name(path))
            .collect::<HashSet<String>>(),
        ));
        assert_eq!(
            installed.common_texture_stems(Engine::PreFox, 714),
            BTreeSet::from([
                "hair".to_owned(),
                "jessie/hair".to_owned(),
                "05 - a/shirt".to_owned()
            ])
        );
        assert_eq!(
            installed.common_texture_stems(Engine::PreFox, 702),
            BTreeSet::from(["skin".to_owned()])
        );
        assert_eq!(
            InstalledPaths::Unknown.common_texture_stems(Engine::PreFox, 714),
            BTreeSet::new()
        );
    }

    #[test]
    fn the_check_walk_reads_the_tables_of_contents_and_no_bin() {
        let temp = scratch("installed_check_walk");
        let pes = temp.path();
        install_list(
            pes,
            &[
                "4cc_08_bins.cpk",
                "4cc_61_midcup.cpk",
                "4cc_99_test.cpk",
                "4cc_63_midcup.cpk",
            ],
        );
        // One byte short of a whole 85-byte record: `compile`'s walk stops on it.
        install_cpk(pes, "4cc_08_bins.cpk", &[(paths::UNI_COLOR, &[0; 84])]);
        let hair = paths::common_texture(Engine::Fox, 714, "hair");
        install_cpk(pes, "4cc_61_midcup.cpk", &[(&hair, b"hair")]);
        let after = paths::common_texture(Engine::Fox, 714, "after");
        install_cpk(pes, "4cc_63_midcup.cpk", &[(&after, b"after")]);

        assert_eq!(
            installed_paths(pes, "4cc_99_test", None, false),
            InstalledPaths::Known(WalkedCpks::from(HashSet::from([
                vtree::fold_name(paths::UNI_COLOR),
                vtree::fold_name(&hair),
            ])))
        );
    }

    #[test]
    fn the_walk_passes_over_the_refs_cpk_only_when_one_is_named() {
        let temp = scratch("installed_walk_refs");
        let pes = temp.path();
        install_list(
            pes,
            &["4cc_08_bins.cpk", "4cc_18_referees.cpk", "4cc_99_test.cpk"],
        );
        let hair = paths::common_texture(Engine::Fox, 714, "hair");
        install_cpk(pes, "4cc_08_bins.cpk", &[(&hair, b"hair")]);
        let skin = paths::common_texture(Engine::Fox, 999, "skin");
        install_cpk(
            pes,
            "4cc_18_referees.cpk",
            &[(&skin, b"skin"), (paths::TEAM_COLOR, &team_color_bin(1))],
        );

        assert_eq!(
            installed_paths(pes, "4cc_99_test", Some("4cc_18_referees"), false),
            InstalledPaths::Known(WalkedCpks::from(HashSet::from([vtree::fold_name(&hair)])))
        );
        assert_eq!(
            installed_paths(pes, "4cc_99_test", None, false),
            InstalledPaths::Known(WalkedCpks::from(HashSet::from([
                vtree::fold_name(&hair),
                vtree::fold_name(&skin),
                vtree::fold_name(paths::TEAM_COLOR),
            ])))
        );
        assert_eq!(
            installed_paths(pes, "4cc_99_test", Some("con"), false),
            InstalledPaths::Unknown,
            "no valid CPK name"
        );
        // `compile`'s walk takes no bin from it either.
        let refs = CpkStem::new("4cc_18_referees").unwrap();
        let (_, _, messages) = working_bins(
            pes,
            &stem(),
            Some(&refs),
            false,
            PesVersion::Pes21,
            true,
            &Templates::embedded(),
        )
        .unwrap();
        assert_eq!(messages, all_bundled());
    }

    #[test]
    fn the_check_walk_is_unknown_wherever_compile_s_would_report_or_stop() {
        let temp = scratch("installed_check_walk_unknown");
        let pes = temp.path();
        assert_eq!(
            installed_paths(&pes.join("PES"), "4cc_99_test", None, false),
            InstalledPaths::Unknown,
            "no PES folder"
        );
        assert_eq!(
            installed_paths(pes, "4cc_99_test", None, false),
            InstalledPaths::Unknown,
            "no list"
        );
        install_list(pes, &["4cc_61_midcup.cpk", "4cc_99_test.cpk"]);
        assert_eq!(
            installed_paths(pes, "4cc_99_test", None, false),
            InstalledPaths::Known(WalkedCpks::from(HashSet::new())),
            "a listed CPK with no file is passed over"
        );
        assert_eq!(
            installed_paths(pes, "con", None, false),
            InstalledPaths::Unknown,
            "no valid CPK name"
        );
        // Opening a directory fails with `PermissionDenied` on Windows.
        let cpk = pes.join("download").join("4cc_61_midcup.cpk");
        #[cfg(windows)]
        fs::create_dir(&cpk).unwrap();
        // Opening a directory succeeds on Unix, opening a link to itself fails (too many links).
        #[cfg(unix)]
        std::os::unix::fs::symlink(&cpk, &cpk).unwrap();
        assert_eq!(
            installed_paths(pes, "4cc_99_test", None, false),
            InstalledPaths::Unknown,
            "a CPK that cannot be opened"
        );
    }

    #[test]
    fn the_run_s_cpk_listed_first_gives_the_bundled_bins() {
        let temp = scratch("installed_first");
        let pes = temp.path();
        install_list(pes, &["4cc_99_test.cpk", "4cc_61_midcup.cpk"]);
        install_cpk(pes, "4cc_61_midcup.cpk", &[(paths::UNI_COLOR, b"midcup")]);
        install_cpk(pes, "4cc_99_test.cpk", &[(paths::UNI_COLOR, b"own")]);

        let (bins, _, messages) = working_bins(
            pes,
            &stem(),
            None,
            false,
            PesVersion::Pes21,
            true,
            &Templates::embedded(),
        )
        .unwrap();
        assert_bundled(&bins, PesVersion::Pes21);
        assert_eq!(messages, all_bundled());
    }

    #[test]
    fn a_listed_cpk_with_no_file_is_passed_over_and_the_next_one_s_bin_taken() {
        let temp = scratch("installed_passed_over");
        let pes = temp.path();
        install_list(
            pes,
            &[
                "4cc_08_bins.cpk",
                "4cc_40_teams.cpk",
                "4cc_61_midcup.cpk",
                "4cc_99_test.cpk",
            ],
        );
        install_cpk(
            pes,
            "4cc_08_bins.cpk",
            &[
                (paths::TEAM_COLOR, &team_color_bin(8)),
                (paths::UNI_COLOR, &uni_color_bin(8)),
            ],
        );
        install_cpk(
            pes,
            "4cc_40_teams.cpk",
            &[(paths::UNI_COLOR, &uni_color_bin(40))],
        );

        let (bins, _, messages) = working_bins(
            pes,
            &stem(),
            None,
            false,
            PesVersion::Pes21,
            true,
            &Templates::embedded(),
        )
        .unwrap();
        assert_eq!(bins.team_color.into_bytes(), team_color_bin(8));
        assert_eq!(bins.uni_color.into_bytes(), uni_color_bin(40));
        assert!(
            bins.uniform_parameter.map(|bin| bin.write())
                == written(&WorkingBins::bundled(
                    PesVersion::Pes21,
                    &Templates::embedded()
                ))
        );
        assert_eq!(
            messages,
            [
                source("TeamColor.bin", "4cc_08_bins.cpk"),
                source("UniColor.bin", "4cc_40_teams.cpk"),
                source("UniformParameter.bin", "bundled"),
            ]
        );
    }

    #[test]
    fn an_installed_uniform_parameter_bin_is_taken_on_pes_21_and_not_looked_for_on_pes_17() {
        let temp = scratch("installed_uniform_parameter");
        let pes = temp.path();
        install_list(pes, &["4cc_08_bins.cpk", "4cc_99_test.cpk"]);
        install_cpk(
            pes,
            "4cc_08_bins.cpk",
            &[(
                paths::UNIFORM_PARAMETER,
                &uniform_parameter_bin("kit configs of 08"),
            )],
        );

        let (bins, _, messages) = working_bins(
            pes,
            &stem(),
            None,
            false,
            PesVersion::Pes21,
            true,
            &Templates::embedded(),
        )
        .unwrap();
        assert_eq!(
            written(&bins),
            Some(uniform_parameter_bin("kit configs of 08"))
        );
        assert_eq!(
            messages[2],
            source("UniformParameter.bin", "4cc_08_bins.cpk")
        );

        let (bins, _, messages) = working_bins(
            pes,
            &stem(),
            None,
            false,
            PesVersion::Pes17,
            true,
            &Templates::embedded(),
        )
        .unwrap();
        assert!(bins.uniform_parameter.is_none());
        assert_eq!(messages, all_bundled()[..2]);
    }

    #[test]
    fn the_walk_gathers_the_nearest_loose_kit_configs_on_pes_17_and_none_on_pes_21() {
        let temp = scratch("installed_loose_kit_configs");
        let pes = temp.path();
        install_list(
            pes,
            &["4cc_08_bins.cpk", "4cc_61_midcup.cpk", "4cc_99_test.cpk"],
        );
        let p1 = paths::kit_config(714, "714_DEF_1st_realUni.bin");
        let p2 = paths::kit_config(714, "714_DEF_2nd_realUni.bin");
        let wrapped = wezlib::compress(&[2; 120]);
        install_cpk(
            pes,
            "4cc_08_bins.cpk",
            &[
                (&p1, &[8; 120]),
                (&p2, &wrapped),
                // Beside the team folders, and the referees' folder: no team's loose config.
                (paths::UNI_COLOR, &uni_color_bin(8)),
                (
                    "common/character0/model/character/uniform/team/referee/referee_DEF_1.bin",
                    &[9; 120],
                ),
                // In a team folder, but no `.bin`.
                (
                    "common/character0/model/character/uniform/team/714/notes.txt",
                    b"notes",
                ),
            ],
        );
        install_cpk(pes, "4cc_61_midcup.cpk", &[(&p1, &[61; 120])]);
        let gathered = |version| {
            working_bins(
                pes,
                &stem(),
                None,
                false,
                version,
                true,
                &Templates::embedded(),
            )
            .unwrap()
            .0
            .loose_kit_configs
        };

        assert_eq!(
            gathered(PesVersion::Pes17),
            BTreeMap::from([
                ("714_DEF_1st_realUni.bin".to_owned(), vec![61; 120]),
                ("714_DEF_2nd_realUni.bin".to_owned(), vec![2; 120]),
            ]),
            "p1 from the nearer CPK, p2 unwrapped"
        );
        assert_eq!(gathered(PesVersion::Pes21), BTreeMap::new());
    }

    #[test]
    fn an_installed_bin_that_does_not_parse_is_the_error_naming_its_cpk() {
        let temp = scratch("installed_bin_unparsable");
        let pes = temp.path();
        install_list(pes, &["4cc_08_bins.cpk", "4cc_99_test.cpk"]);
        // One byte short of a whole 85-byte record.
        install_cpk(pes, "4cc_08_bins.cpk", &[(paths::UNI_COLOR, &[0; 84])]);

        let Err(unreadable) = working_bins(
            pes,
            &stem(),
            None,
            false,
            PesVersion::Pes21,
            true,
            &Templates::embedded(),
        ) else {
            panic!("a bin that does not parse must be the error");
        };
        assert_eq!(
            unreadable.path,
            pes.join("download").join("4cc_08_bins.cpk")
        );
        assert_eq!(
            format!("{:#}", unreadable.error),
            format!(
                "cannot read {}: UniColor.bin is 84 bytes, not a whole number of 85-byte records",
                paths::UNI_COLOR
            )
        );
    }

    #[test]
    fn a_list_that_exists_but_cannot_be_read_is_the_error() {
        let temp = scratch("installed_list_unreadable");
        let pes = temp.path();
        let list = pes.join("download").join("DpFileList.bin");
        fs::create_dir_all(&list).unwrap();

        let Err(unreadable) = working_bins(
            pes,
            &stem(),
            None,
            false,
            PesVersion::Pes21,
            true,
            &Templates::embedded(),
        ) else {
            panic!("a list that cannot be read must be the error, not a missing list");
        };
        assert_eq!(unreadable.path, list);
    }

    #[test]
    fn a_listed_cpk_that_exists_but_cannot_be_opened_is_the_error() {
        let temp = scratch("installed_cpk_unopenable");
        let pes = temp.path();
        install_list(pes, &["4cc_61_midcup.cpk", "4cc_99_test.cpk"]);
        let cpk = pes.join("download").join("4cc_61_midcup.cpk");
        // Opening a directory fails with `PermissionDenied` on Windows.
        #[cfg(windows)]
        fs::create_dir(&cpk).unwrap();
        // Opening a directory succeeds on Unix, opening a link to itself fails (too many links).
        #[cfg(unix)]
        std::os::unix::fs::symlink(&cpk, &cpk).unwrap();

        let Err(unreadable) = working_bins(
            pes,
            &stem(),
            None,
            false,
            PesVersion::Pes21,
            true,
            &Templates::embedded(),
        ) else {
            panic!("a CPK that cannot be opened must be the error, not a CPK with no file");
        };
        assert_eq!(unreadable.path, cpk);
    }

    #[test]
    fn in_multi_cpk_mode_the_bins_cpk_supplies_the_working_bins_first() {
        let temp = scratch("installed_multicpk_bins");
        let pes = temp.path();
        // A lower CPK's TeamColor.bin (L), the bins CPK's own (B), and a teams part listed
        // after the boundary, which the walk never reaches.
        install_list(
            pes,
            &["4cc_06_gameplay.cpk", "4cc_08_bins.cpk", "4cc_41_teams.cpk"],
        );
        let lower_color = team_color_bin(0x11);
        let bins_color = team_color_bin(0x22);
        install_cpk(
            pes,
            "4cc_06_gameplay.cpk",
            &[(paths::TEAM_COLOR, &lower_color)],
        );
        // The bins CPK's texture is no entry of a CPK listed before the run's: the lookups
        // do not see it.
        let bins_texture = paths::common_texture(Engine::Fox, 714, "bins");
        install_cpk(
            pes,
            "4cc_08_bins.cpk",
            &[(paths::TEAM_COLOR, &bins_color), (&bins_texture, b"bins")],
        );
        let stem = CpkStem::new("4cc_08_bins").unwrap();

        // Multi-CPK mode: the bins CPK is the boundary, walked first, so its TeamColor.bin
        // supplies the working bin over the lower CPK's.
        let (bins, installed, messages) = working_bins(
            pes,
            &stem,
            None,
            true,
            PesVersion::Pes21,
            true,
            &Templates::embedded(),
        )
        .unwrap();
        assert_eq!(bins.team_color.into_bytes(), bins_color);
        assert_eq!(
            messages,
            [
                source("TeamColor.bin", "4cc_08_bins.cpk"),
                source("UniColor.bin", "bundled"),
                source("UniformParameter.bin", "bundled"),
            ]
        );
        assert_eq!(
            installed,
            InstalledPaths::Known(WalkedCpks::from(HashSet::from([vtree::fold_name(
                paths::TEAM_COLOR
            ),]))),
            "the lower CPK's entries alone: the bins CPK's are not the lookups'"
        );

        // A run whose own CPK is the bins CPK's name, not in multi-CPK mode: its own CPK is
        // skipped, and the lower CPK's TeamColor.bin supplies the working bin.
        let (bins, _, messages) = working_bins(
            pes,
            &stem,
            None,
            false,
            PesVersion::Pes21,
            true,
            &Templates::embedded(),
        )
        .unwrap();
        assert_eq!(bins.team_color.into_bytes(), lower_color);
        assert_eq!(
            messages,
            [
                source("TeamColor.bin", "4cc_06_gameplay.cpk"),
                source("UniColor.bin", "bundled"),
                source("UniformParameter.bin", "bundled"),
            ]
        );
    }

    #[test]
    fn in_multi_cpk_mode_a_team_s_record_is_taken_from_the_bins_cpk_itself_first() {
        let temp = scratch("installed_multicpk_records");
        let pes = temp.path();
        install_list(
            pes,
            &["4cc_06_gameplay.cpk", "4cc_08_bins.cpk", "4cc_41_teams.cpk"],
        );
        let below_record = SharedIds {
            boots: BTreeMap::from([(644, "Below".to_owned())]),
            ..SharedIds::default()
        };
        let boundary_record = SharedIds {
            boots: BTreeMap::from([(645, "Boundary".to_owned())]),
            ..SharedIds::default()
        };
        // Team 715's record the bins CPK alone holds, team 716's the lower CPK alone.
        let boundary_only = SharedIds {
            boots: BTreeMap::from([(646, "BoundaryOnly".to_owned())]),
            ..SharedIds::default()
        };
        let lower_only = SharedIds {
            boots: BTreeMap::from([(647, "LowerOnly".to_owned())]),
            ..SharedIds::default()
        };
        install_cpk(
            pes,
            "4cc_06_gameplay.cpk",
            &[
                (&paths::shared_ids(714), &below_record.write()),
                (&paths::shared_ids(716), &lower_only.write()),
            ],
        );
        install_cpk(
            pes,
            "4cc_08_bins.cpk",
            &[
                (&paths::shared_ids(714), &boundary_record.write()),
                (&paths::shared_ids(715), &boundary_only.write()),
            ],
        );
        let stem = CpkStem::new("4cc_08_bins").unwrap();

        let (bins, installed, _) = working_bins(
            pes,
            &stem,
            None,
            true,
            PesVersion::Pes21,
            true,
            &Templates::embedded(),
        )
        .unwrap();
        assert_eq!(
            installed.shared_ids(714),
            Some(&boundary_record),
            "the previous output's record, in the bins CPK itself, wins over the one below"
        );
        // The bins CPK's own records are carried into the output replacing it; the lower
        // CPK's are merged for the lookups but not carried.
        assert_eq!(bins.shared_ids.len(), 2, "the bins CPK's records alone");
        assert_eq!(bins.shared_ids.get(&714), Some(&boundary_record));
        assert_eq!(bins.shared_ids.get(&715), Some(&boundary_only));
        assert!(
            !bins.shared_ids.contains_key(&716),
            "a lower CPK's record is not carried"
        );
        assert_eq!(installed.shared_ids(715), Some(&boundary_only));
        assert_eq!(installed.shared_ids(716), Some(&lower_only));

        // Single-CPK mode: the run's own CPK is not read; the record comes from below it,
        // and nothing is carried.
        let (bins, installed, _) = working_bins(
            pes,
            &stem,
            None,
            false,
            PesVersion::Pes21,
            true,
            &Templates::embedded(),
        )
        .unwrap();
        assert!(bins.shared_ids.is_empty(), "no boundary, nothing carried");
        assert_eq!(installed.shared_ids(714), Some(&below_record));
        // `check`'s walk reads the records too, the boundary's first with `multicpk` on.
        for (multicpk, record) in [(true, &boundary_record), (false, &below_record)] {
            let walked = installed_paths(pes, "4cc_08_bins", None, multicpk);
            assert_eq!(
                walked.shared_ids(714),
                Some(record),
                "check, multicpk {multicpk}"
            );
        }

        // Single-CPK mode with the run's own CPK listed above both: the nearer one's record.
        let stem = CpkStem::new("4cc_41_teams").unwrap();
        let (_, installed, _) = working_bins(
            pes,
            &stem,
            None,
            false,
            PesVersion::Pes21,
            true,
            &Templates::embedded(),
        )
        .unwrap();
        assert_eq!(
            installed.shared_ids(714),
            Some(&boundary_record),
            "the nearer of two CPKs below the run's own"
        );
    }

    #[test]
    fn in_multi_cpk_mode_the_bins_cpk_s_loose_kit_configs_are_carried() {
        let temp = scratch("installed_multicpk_carried_configs");
        let pes = temp.path();
        install_list(
            pes,
            &["4cc_06_gameplay.cpk", "4cc_08_bins.cpk", "4cc_41_teams.cpk"],
        );
        let p1_714 = paths::kit_config(714, "714_DEF_1st_realUni.bin");
        let p1_730 = paths::kit_config(730, "730_DEF_1st_realUni.bin");
        let boundary_p1 = [0x22; 120];
        let lower_p1_714 = [0x11; 120];
        let lower_p1_730 = [0x33; 120];
        let boundary_bins = three_bins(0x22);
        let lower_bins = three_bins(0x11);
        let boundary_entries: Vec<(&str, &[u8])> = boundary_bins
            .iter()
            .map(|(path, bytes)| (*path, bytes.as_slice()))
            .chain([(p1_714.as_str(), &boundary_p1[..])])
            .collect();
        let lower_entries: Vec<(&str, &[u8])> = lower_bins
            .iter()
            .map(|(path, bytes)| (*path, bytes.as_slice()))
            .chain([
                (p1_714.as_str(), &lower_p1_714[..]),
                (p1_730.as_str(), &lower_p1_730[..]),
            ])
            .collect();
        install_cpk(pes, "4cc_08_bins.cpk", &boundary_entries);
        install_cpk(pes, "4cc_06_gameplay.cpk", &lower_entries);
        let stem = CpkStem::new("4cc_08_bins").unwrap();

        // On every version the bins CPK's own loose config alone is carried; a lower
        // CPK's never is.
        for version in [PesVersion::Pes21, PesVersion::Pes17] {
            let (bins, _, messages) = working_bins(
                pes,
                &stem,
                None,
                true,
                version,
                true,
                &Templates::embedded(),
            )
            .unwrap();
            if version.engine() == Engine::Fox {
                assert_eq!(
                    written(&bins),
                    Some(uniform_parameter_bin("configs of 22")),
                    "{version}"
                );
                assert_eq!(
                    messages,
                    [
                        source("TeamColor.bin", "4cc_08_bins.cpk"),
                        source("UniColor.bin", "4cc_08_bins.cpk"),
                        source("UniformParameter.bin", "4cc_08_bins.cpk"),
                    ]
                );
            } else {
                assert!(bins.uniform_parameter.is_none());
                assert_eq!(
                    messages,
                    [
                        source("TeamColor.bin", "4cc_08_bins.cpk"),
                        source("UniColor.bin", "4cc_08_bins.cpk"),
                    ]
                );
                // On PES 15-17 the boundary's configs seed the working loose configs as
                // the walk's nearest, the lower CPK's filling in behind them.
                assert_eq!(
                    bins.loose_kit_configs,
                    BTreeMap::from([
                        ("714_DEF_1st_realUni.bin".to_owned(), vec![0x22; 120]),
                        ("730_DEF_1st_realUni.bin".to_owned(), vec![0x33; 120]),
                    ]),
                    "{version}"
                );
            }
            assert_eq!(
                bins.carried_kit_configs,
                BTreeMap::from([((714, "714_DEF_1st_realUni.bin".to_owned()), vec![0x22; 120])]),
                "{version}: the bins CPK's 714 p1 alone, never the lower CPK's 730 p1"
            );
            assert_eq!(
                bins.team_color.into_bytes(),
                team_color_bin(0x22),
                "{version}"
            );
            assert_eq!(bins.uni_color.into_bytes(), uni_color_bin(0x22));
        }

        // Single-CPK mode with the same stem: the run's own CPK is skipped, the lower
        // CPK's bins supply the working bins, and nothing is carried.
        let (bins, _, _) = working_bins(
            pes,
            &stem,
            None,
            false,
            PesVersion::Pes21,
            true,
            &Templates::embedded(),
        )
        .unwrap();
        assert_eq!(bins.team_color.into_bytes(), team_color_bin(0x11));
        assert!(
            bins.carried_kit_configs.is_empty(),
            "no boundary walked, nothing carried"
        );
    }

    #[test]
    fn a_loose_kit_config_is_named_by_a_digit_team_folder_and_a_bin_file() {
        let config = "714_DEF_1st_realUni.bin";
        assert_eq!(
            loose_kit_config_name(&format!("{}{config}", paths::kit_config(714, ""))),
            Some((714, config))
        );
        let configs = paths::TEAM_KIT_CONFIGS;
        for path in [
            format!("{configs}//{config}"),
            format!("{configs}+5/{config}"),
            format!("{configs}7a/{config}"),
        ] {
            assert_eq!(loose_kit_config_name(&path), None, "{path}");
        }
    }
}
