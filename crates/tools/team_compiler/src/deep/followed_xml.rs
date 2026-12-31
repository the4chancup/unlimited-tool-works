//! A member's own `face.xml` on PES 18 to 21 (`spec/team_compiler/messages.md` "User-supplied
//! `face.xml`"). Those games read no such file, but an export made for the older ones says in it
//! which `.mtl` each model takes, so the compiler follows it for the `.model` files of its
//! folder, and for the models of `Common/` that it names. It is read once, before the rest of the
//! deep pass, which runs on the export without the models that it leaves out, and with a
//! `.common` link for each entry that brings in a model of `Common/`, or a kit set of them, or
//! takes a `.mtl` from a subfolder of `Common/`.

use std::collections::BTreeSet;

use aesthetics_export::{
    AestheticsExportDraft, ContentFinding, Disposition, FileDescriptor, FileKind, IssueScope,
    KitToken, ModelFormat, SharedKind, ValidatedAestheticsExport, common_link_target,
    kit_path_token, kit_token,
};
use pes_version::{Engine, PesVersion};
use vtree::ScopePath;

use super::{relative, user_xml_findings};
use crate::face_xml::DEFAULT_TYPE;
use crate::messages::Code;
use crate::mtl_search::{XmlMaterial, XmlMaterials};
use crate::plan::roles::{
    FolderModels, below_common, file_stem, is_common_file, is_direct_root_folder_file,
    is_user_face_xml, role_files, selected_common_model,
};
use crate::reader::ContentSource;
use crate::templates;
use crate::texture_lookup::split;
use crate::user_face_xml::{
    Child, FaceFiles, HAIR_MATERIAL, ModelElement, Reference, UserFaceXml, hair_file,
    loaded_by_name, names_file, reference, resolve, variant_of,
};

/// What the `face.xml` files of one export say on PES 18 to 21 (`follow_xmls`).
#[derive(Debug, Default, PartialEq)]
pub(crate) struct FollowedXmls {
    /// The Errors of each xml, which drop its folder, and one finding on each `.model` that the
    /// xml of its folder leaves out, which drops that file: `xml_model_unlisted` when no entry
    /// names it, `xml_level_lod` when only entries at a `level` other than 0 do.
    pub(crate) findings: Vec<ContentFinding>,
    /// What the entries say of the materials of the models they name.
    pub(crate) materials: XmlMaterials,
    /// The export paths of the xmls that were followed, any other being `xml_ignored_fox`, and of
    /// `links`: the files that get no note on their name.
    pub(crate) followed: BTreeSet<ScopePath>,
    /// The `.common` links that stand for the entries naming a model of `Common/`, or a kit set of
    /// them (`common_link`), or a `.mtl` below one of its subfolders (`link_mtl`), each with the
    /// path of its xml's folder. No file of the export is behind one: `add_links` puts them among
    /// the folder's files.
    pub(crate) links: Vec<(ScopePath, FileDescriptor)>,
}

impl FollowedXmls {
    /// Adds each of `links` to the files of its folder in `draft`, the parsed export that the
    /// report is derived from, so that everything after reads it as a member's own link.
    pub(crate) fn add_links(
        links: Vec<(ScopePath, FileDescriptor)>,
        draft: &mut AestheticsExportDraft,
    ) {
        for (path, link) in links {
            let folder = draft
                .players
                .iter_mut()
                .chain(&mut draft.faces)
                .find(|folder| folder.path == path)
                .expect("a followed xml is a file of a player or a face folder of the draft");
            folder.files.push(link);
        }
    }

    /// Takes the links of `add_links`, those among `followed`, out of `draft` again. Once no
    /// finding is left to derive, the draft is the list of the files the export holds, which the
    /// window shows with their sizes.
    pub(crate) fn remove_links(followed: &BTreeSet<ScopePath>, draft: &mut AestheticsExportDraft) {
        for folder in draft.players.iter_mut().chain(&mut draft.faces) {
            folder
                .files
                .retain(|file| file.kind != FileKind::CommonLink || !followed.contains(&file.path));
        }
    }
}

/// Follows the members' own `face.xml` files of `export`, read from `content`, for a target of
/// `version`. Nothing on PES 15 to 17, where the xml is the face's own and the deep pass checks
/// it.
///
/// An xml is followed where a face reads the folder (a player folder that gets a face, or a
/// shared `Faces/` one) and the folder holds a `.model` to compile (`FolderModels::passed_over`),
/// so one in a folder with none is ignored even when it names a model of `Common/`.
/// Each speaks for its own folder alone, a player's beside the one of the face he links.
///
/// The findings are only those that choose what is compiled. The other Warnings and Infos of an
/// xml are about the file that PES 15 to 17 get, and none is written here.
pub(crate) fn follow_xmls(
    export: &ValidatedAestheticsExport,
    content: &ContentSource,
    version: PesVersion,
) -> FollowedXmls {
    let engine = version.engine();
    let mut found = FollowedXmls::default();
    match engine {
        Engine::PreFox => return found,
        Engine::Fox => {}
    }
    // The referee template's files as PES 15-17 hold them, the games the xml was written for:
    // the Fox template has none, and an entry naming one would be `xml_model_not_found`.
    let template_common = if export.team_name.is_referees() {
        templates::referee_common_paths(Engine::PreFox)
    } else {
        Vec::new()
    };
    let players = export
        .players
        .iter()
        .filter(|player| !player.has_no_face_folder())
        .map(|player| (&player.path, &player.files, None));
    let faces = export
        .faces
        .iter()
        .map(|face| (&face.path, &face.files, Some(SharedKind::Face)));
    for (folder, files, kind) in players.chain(faces) {
        let Some(xml_file) = files.iter().find(|file| is_user_face_xml(folder, file)) else {
            continue;
        };
        let in_place = role_files(folder, files);
        let folder_models = FolderModels::of_part_source(
            folder,
            files,
            std::slice::from_ref(&in_place),
            false,
            kind,
            engine,
        );
        let models: Vec<&FileDescriptor> = in_place
            .into_iter()
            .filter(|file| {
                file.kind == FileKind::Model(ModelFormat::PesModel)
                    && !folder_models.passed_over(folder, file)
            })
            .collect();
        if models.is_empty() {
            continue;
        }
        let face_files = FaceFiles {
            own: files,
            linked_face: None,
            common: &export.common,
            template_common: &template_common,
            folder,
        };
        let scope = IssueScope::Folder(folder.clone());
        let outcome = user_xml_findings(content, xml_file, &face_files, version, &scope);
        found.followed.insert(xml_file.path.clone());
        found.findings.extend(
            outcome
                .findings
                .into_iter()
                .filter(|finding| finding.disposition == Disposition::DropFolder),
        );
        if let Some(xml) = outcome.parsed {
            follow_entries(&xml, &models, &face_files, &mut found);
        }
    }
    found
}

/// Adds to `found` what the entries of `xml` say of `models`, the `.model` files to compile of
/// the folder whose files are `files`: the `.mtl` of each model that an entry names, or
/// `xml_model_unlisted` on a model that none names. The near hair needs no entry, as in the games
/// that load it by name (`loaded_by_name`), and takes `hair.mtl` then. A model with no `.mtl` here
/// is left to the search by name (`mtl_search::fox_mtl_for`). Then the link of each entry naming a
/// model of `Common/`, or a kit set of them, with its `.mtl` (`follow_common`).
///
/// An entry at a `level` other than 0 brings nothing in, because PES 2017 does not draw its model
/// up close, while a converted model shows at every distance. A model that only such entries name
/// is `xml_level_lod`.
fn follow_entries(
    xml: &UserFaceXml,
    models: &[&FileDescriptor],
    files: &FaceFiles,
    found: &mut FollowedXmls,
) {
    let (entries, at_other_levels): (Vec<&ModelElement>, Vec<&ModelElement>) = xml
        .children
        .iter()
        .filter_map(|child| match child {
            Child::Model(entry) => Some(entry),
            Child::Dif(_) | Child::Other(_) => None,
        })
        .partition(|entry| entry.other_level().is_none());
    for model in models {
        let below = relative(&model.path, files.folder);
        let (material, xml_type) = match naming(&entries, &below) {
            Some(entry) => (
                entry
                    .attribute("material")
                    .and_then(|material| material_of(&reference(material), &below, files)),
                type_of(entry),
            ),
            None if loaded_by_name(&below) => (
                hair_file(HAIR_MATERIAL, FileKind::Mtl, files),
                DEFAULT_TYPE.to_owned(),
            ),
            None => {
                let level = naming(&at_other_levels, &below).and_then(ModelElement::other_level);
                let code = match level {
                    Some(_) => Code::XmlLevelLod,
                    None => Code::XmlModelUnlisted,
                };
                let mut context = vec![("file", below)];
                context.extend(level.map(|level| ("level", level.to_owned())));
                found.findings.push(ContentFinding {
                    code: code.as_str(),
                    scope: IssueScope::File(model.path.clone()),
                    context,
                    disposition: Disposition::DropFile,
                    pass_through_eligible: false,
                });
                continue;
            }
        };
        if let Some(material) = material {
            link_mtl(material, files, found);
        }
        let said = XmlMaterial {
            mtl: material.map(|material| material.path.clone()),
            xml_type,
        };
        found.materials.insert(model.path.clone(), said);
    }
    follow_common(&entries, files, found);
}

/// The first of `entries` that names the file at `below`, its path below the folder.
fn naming<'a>(entries: &[&'a ModelElement], below: &str) -> Option<&'a ModelElement> {
    entries.iter().copied().find(|entry| {
        entry
            .attribute("path")
            .is_some_and(|path| names_file(path, below))
    })
}

/// Adds to `found` a link to `mtl`, which an entry of the xml of the folder whose files are `files`
/// names, when it lies below a subfolder of `Common/`: the games read such a file, and the textures
/// beside it, only where a link reaches it (`plan::roles::linked_common_files`).
fn link_mtl(mtl: &FileDescriptor, files: &FaceFiles, found: &mut FollowedXmls) {
    if !is_common_file(&mtl.path) || is_direct_root_folder_file(&mtl.path) {
        return;
    }
    let link = link_to(below_common(&mtl.path), files);
    if !files.own.iter().any(|file| file.path == link) {
        add_link(link, files, found);
    }
}

/// The path of a `.common` link in the folder of `files` to `below`, a path below `Common/`.
fn link_to(below: &str, files: &FaceFiles) -> ScopePath {
    ScopePath::new(&format!("{}/{below}.common", files.folder.as_str()))
        .expect("a folder's path and a path below `Common/` make a path")
}

/// Adds `link` to the links of `found`, once, as one of the folder of `files`. An entry says what
/// it stands for, and there is no file to rename, so it gets none of the notes on a file's name.
fn add_link(link: ScopePath, files: &FaceFiles, found: &mut FollowedXmls) {
    if found.followed.insert(link.clone()) {
        found.links.push((
            files.folder.clone(),
            FileDescriptor {
                path: link.clone(),
                source: link,
                size: 0,
                kind: FileKind::CommonLink,
            },
        ));
    }
}

/// The type `entry` gives its model. An entry with none is an Error, which drops its folder
/// (`xml_model_type_missing`).
fn type_of(entry: &ModelElement) -> String {
    entry.attribute("type").unwrap_or(DEFAULT_TYPE).to_owned()
}

/// Adds to `found` a link for each of `entries`, those of the xml of the folder whose files are
/// `files`, that names a model of `Common/`, or a kit set of them (`common_link`), with the `.mtl`
/// that the entry gives the model the link loads. A model that a link of the folder's own, or an
/// entry before, brings already gets no second link, which would double it.
fn follow_common(entries: &[&ModelElement], files: &FaceFiles, found: &mut FollowedXmls) {
    // Each link of the folder, with the model it loads.
    let mut links: Vec<(ScopePath, &ScopePath)> = files
        .own
        .iter()
        .filter(|file| file.kind == FileKind::CommonLink)
        .filter_map(|file| {
            let linked = common_link_target(&file.path, files.folder)?;
            let model = selected_common_model(files.common, &linked, Engine::Fox)?;
            Some((file.path.clone(), &model.path))
        })
        .collect();
    for entry in entries {
        let Some((link, model)) = entry
            .attribute("path")
            .and_then(|path| common_link(&reference(path), files))
        else {
            continue;
        };
        let known = links.iter().find(|(_, loaded)| *loaded == &model.path);
        let link = match known {
            Some((link, _)) => link.clone(),
            None => {
                links.push((link.clone(), &model.path));
                add_link(link.clone(), files, found);
                link
            }
        };
        let material = entry.attribute("material").and_then(|material| {
            material_of(&reference(material), below_common(&model.path), files)
        });
        let said = found.materials.entry(link).or_insert_with(|| XmlMaterial {
            mtl: None,
            xml_type: type_of(entry),
        });
        // The first entry that names a `.mtl` for the model gives it.
        if let (None, Some(material)) = (&said.mtl, material) {
            said.mtl = Some(material.path.clone());
            link_mtl(material, files, found);
        }
    }
}

/// The `.common` link in the folder of `files` that stands for `path`, an entry's, when it names
/// a model of the export's `Common/` (`Players/05 - A/legs.model.common` for
/// `team_common_folder/legs.model`) or a kit set of them (`parts_kitN.model.common` there for
/// `team_common_folder/oral_parts_kitN_win32.model`), named as `Common/` spells it, with the model
/// that such a link loads. `None` for any other path.
fn common_link<'a>(
    path: &Reference,
    files: &FaceFiles<'a>,
) -> Option<(ScopePath, &'a FileDescriptor)> {
    let Reference::Common { file_name } = path else {
        return None;
    };
    let below = below_common(&resolve(path, files, FileKind::Model(ModelFormat::PesModel))?.path);
    let linked = match kit_token(file_stem(split(file_name).1)) {
        Some((KitToken::Reference, _)) => kit_path_token(below)?.1,
        Some((KitToken::Variant(_) | KitToken::Fallback, _)) | None => below.to_owned(),
    };
    let model = selected_common_model(files.common, &linked, Engine::Fox)?;
    Some((link_to(&linked, files), model))
}

/// The `.mtl` that the `material` of an entry gives the model at `below`, its path below the
/// folder: for a model of a kit set and a `material` that names a set too, the member of the
/// model's own token (`pants_kitF.mtl` for `pants_kitF.model`), since only one model of the set
/// is compiled and it stands for no other kit; else the file `resolve` finds. `None` for a
/// `material` that names no file of the export.
fn material_of<'a>(
    material: &Reference,
    below: &str,
    files: &FaceFiles<'a>,
) -> Option<&'a FileDescriptor> {
    let named = match material {
        Reference::Local(path) => Some((path, files.own_local(FileKind::Mtl))),
        Reference::Common { file_name } => Some((file_name, files.in_common(FileKind::Mtl))),
        Reference::CommonInvalid | Reference::GameCommon(_) | Reference::Unchecked(_) => None,
    };
    let own_token = match kit_token(file_stem(split(below).1)) {
        Some((token @ (KitToken::Variant(_) | KitToken::Fallback), _)) => Some(token),
        Some((KitToken::Reference, _)) | None => None,
    };
    if let (Some((referenced, candidates)), Some(token)) = (named, own_token)
        && let Some((_, file)) = candidates
            .into_iter()
            .find(|(path, _)| variant_of(referenced, path) == Some(token))
    {
        return Some(file);
    }
    resolve(material, files, FileKind::Mtl)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deep::tests::followed;
    use crate::testing::scratch;

    /// A `face.xml` of `entries`, each a (path, material) pair.
    fn xml(entries: &[(&str, &str)]) -> Vec<u8> {
        let models: String = entries
            .iter()
            .map(|(path, material)| {
                format!(r#"<model level="0" type="parts" path="{path}" material="{material}"/>"#)
            })
            .collect();
        format!("<config>{models}</config>").into_bytes()
    }

    /// Each finding of `found` as its code, its scope's path and its disposition.
    fn lines(found: &FollowedXmls) -> Vec<String> {
        found
            .findings
            .iter()
            .map(|finding| {
                let (IssueScope::File(path) | IssueScope::Folder(path)) = &finding.scope else {
                    panic!("{:?}", finding.scope);
                };
                format!(
                    "{} [{:?}] {}",
                    finding.code,
                    finding.disposition,
                    path.as_str()
                )
            })
            .collect()
    }

    /// The model and `.mtl` paths of `found`'s materials.
    fn pairs(found: &FollowedXmls) -> Vec<(&str, &str)> {
        found
            .materials
            .iter()
            .filter_map(|(model, said)| Some((model.as_str(), said.mtl.as_ref()?.as_str())))
            .collect()
    }

    /// The files at `paths`, each of four bytes no reader accepts: only an xml is read here.
    fn junk<'a>(paths: &[&'a str]) -> Vec<(&'a str, Vec<u8>)> {
        paths.iter().map(|path| (*path, b"junk".to_vec())).collect()
    }

    #[test]
    fn an_xml_is_followed_where_a_face_reads_the_folder_and_it_holds_a_model_to_compile() {
        let temp = scratch("follow_folders");
        let mut files = junk(&[
            // His own and his linked face's, each for its own folder.
            "Players/03 - A/hat.model",
            "Players/03 - A/z.mtl",
            "Faces/Round/hat.model",
            "Faces/Round/z.mtl",
            // His face's alone: his own model is searched for as without an xml.
            "Players/04 - B/hat.model",
            "Players/04 - B/z.mtl",
            // Nothing to compile: an FMDL beats the one model; the distant hair alone.
            "Players/05 - C/hat.fmdl",
            "Players/05 - C/hat.model",
            "Players/06 - D/Hair_D_win32.model",
            // No face folder.
            "Players/07 - E/kit_boots.model",
            "Players/07 - E/z.mtl",
            // No face.
            "Boots/Crocs/boots.model",
            "Boots/Crocs/z.mtl",
        ]);
        files.extend([
            ("Players/03 - A/Round.face", Vec::new()),
            ("Players/04 - B/Round.face", Vec::new()),
            ("Players/07 - E/ingame_face.toml", Vec::new()),
            ("Players/07 - E/Crocs.boots", Vec::new()),
            (
                "Players/03 - A/face.xml",
                xml(&[("./hat.model", "./z.mtl")]),
            ),
            ("Faces/Round/face.xml", xml(&[("./hat.model", "./z.mtl")])),
        ]);
        // Each of the others would be an Error, were it followed.
        for ignored in [
            "Players/05 - C/face.xml",
            "Players/06 - D/face.xml",
            "Players/07 - E/face.xml",
            "Boots/Crocs/face.xml",
        ] {
            files.push((ignored, b"not an xml".to_vec()));
        }

        let found = followed("co Midcup Follow", PesVersion::Pes21, temp.path(), &files);

        assert_eq!(lines(&found), Vec::<String>::new());
        assert_eq!(
            found
                .followed
                .iter()
                .map(ScopePath::as_str)
                .collect::<Vec<_>>(),
            ["Faces/Round/face.xml", "Players/03 - A/face.xml"]
        );
        assert_eq!(
            pairs(&found),
            [
                ("Faces/Round/hat.model", "Faces/Round/z.mtl"),
                ("Players/03 - A/hat.model", "Players/03 - A/z.mtl"),
            ]
        );
        // PES 17 checks its xmls in the deep pass.
        let found = followed("co Midcup Follow", PesVersion::Pes17, temp.path(), &files);
        assert_eq!(found, FollowedXmls::default());
    }

    #[test]
    fn a_local_reference_does_not_look_in_the_face_that_the_player_links() {
        let temp = scratch("follow_linked_face");
        let mut files = junk(&[
            "Players/03 - A/hat.model",
            "Faces/Round/hat.model",
            "Faces/Round/z.mtl",
        ]);
        let naming_z = xml(&[("./hat.model", "./z.mtl")]);
        files.extend([
            ("Players/03 - A/Round.face", Vec::new()),
            ("Players/03 - A/face.xml", naming_z.clone()),
            ("Players/04 - B/Round.face", Vec::new()),
            ("Faces/Round/face.xml", naming_z),
        ]);

        let found = followed("co Midcup Follow", PesVersion::Pes21, temp.path(), &files);

        assert_eq!(
            lines(&found),
            ["xml_model_not_found [DropFolder] Players/03 - A"]
        );
    }

    #[test]
    fn each_model_takes_its_entry_s_mtl_the_hair_its_own_and_the_rest_are_left_out() {
        let temp = scratch("follow_models");
        let mut files = junk(&[
            "Players/05 - A/hat.model",
            "Players/05 - A/cap.model",
            "Players/05 - A/scarf.model",
            "Players/05 - A/spare.model",
            "Players/05 - A/sub/hair_high_win32.model",
            // Beaten, and named by no entry.
            "Players/05 - A/mask.fmdl",
            "Players/05 - A/mask.model",
            // The search by name would take `h.mtl` for the hair.
            "Players/05 - A/hair_high_win32.model",
            "Players/05 - A/hair_d_win32.model",
            "Players/05 - A/hair.mtl",
            "Players/05 - A/h.mtl",
            // The same hair, named by an entry.
            "Players/06 - B/hair_high_win32.model",
            "Players/06 - B/hair.mtl",
            "Players/06 - B/wig.mtl",
            "Common/cloth.mtl",
        ]);
        files.extend([
            ("Players/05 - A/linked.mtl.common", Vec::new()),
            ("Common/linked.mtl", b"junk".to_vec()),
            (
                "Players/05 - A/face.xml",
                xml(&[
                    ("./hat.model", "team_common_folder/cloth.mtl"),
                    ("./scarf.model", "./linked.mtl"),
                    // A game path, which names no file of the export: the search is left to it.
                    ("./cap.model", "model/character/face/common/x.mtl"),
                ]),
            ),
            (
                "Players/06 - B/face.xml",
                xml(&[("./hair_high_*.model", "./wig.mtl")]),
            ),
        ]);

        let found = followed("co Midcup Follow", PesVersion::Pes21, temp.path(), &files);

        assert_eq!(
            lines(&found),
            [
                "xml_model_unlisted [DropFile] Players/05 - A/spare.model",
                "xml_model_unlisted [DropFile] Players/05 - A/sub/hair_high_win32.model",
            ]
        );
        assert!(
            found
                .findings
                .iter()
                .all(|finding| !finding.pass_through_eligible),
            "`pass_through` would bring back a model left out"
        );
        assert_eq!(
            pairs(&found),
            [
                (
                    "Players/05 - A/hair_high_win32.model",
                    "Players/05 - A/hair.mtl"
                ),
                ("Players/05 - A/hat.model", "Common/cloth.mtl"),
                ("Players/05 - A/scarf.model", "Common/linked.mtl"),
                (
                    "Players/06 - B/hair_high_win32.model",
                    "Players/06 - B/wig.mtl"
                ),
            ]
        );
    }

    #[test]
    fn an_entry_at_a_level_other_than_0_brings_nothing_in() {
        let temp = scratch("follow_levels");
        let mut files = junk(&[
            "Players/05 - A/face_high_win32.model",
            "Players/05 - A/hat.model",
            "Players/05 - A/hair_high_win32.model",
            "Players/05 - A/hair.mtl",
            "Players/05 - A/far.mtl",
            "Players/05 - A/near.mtl",
            "Common/legs.model",
        ]);
        let models: String = [
            ("4", "./face_high_*.model", "./near.mtl"),
            // Named at both levels: the entry at 0 has the say, wherever it stands.
            ("1", "./hat.model", "./far.mtl"),
            ("0", "./hat.model", "./near.mtl"),
            ("1", "./hat.model", "./far.mtl"),
            // The game loads the hair by its name all the same.
            ("4", "./hair_high_*.model", "./far.mtl"),
            ("4", "team_common_folder/legs.model", "./near.mtl"),
        ]
        .iter()
        .map(|(level, path, material)| {
            format!(r#"<model level="{level}" type="parts" path="{path}" material="{material}"/>"#)
        })
        .collect();
        files.push((
            "Players/05 - A/face.xml",
            format!("<config>{models}</config>").into_bytes(),
        ));

        let found = followed("co Midcup Follow", PesVersion::Pes21, temp.path(), &files);

        assert_eq!(
            lines(&found),
            ["xml_level_lod [DropFile] Players/05 - A/face_high_win32.model"]
        );
        assert_eq!(
            found.findings[0].context,
            [
                ("file", "face_high_win32.model".to_owned()),
                ("level", "4".to_owned())
            ]
        );
        assert!(
            !found.findings[0].pass_through_eligible,
            "`pass_through` would show the model at every distance"
        );
        assert_eq!(found.links, []);
        assert_eq!(
            pairs(&found),
            [
                (
                    "Players/05 - A/hair_high_win32.model",
                    "Players/05 - A/hair.mtl"
                ),
                ("Players/05 - A/hat.model", "Players/05 - A/near.mtl"),
            ]
        );
    }

    #[test]
    fn a_kit_set_s_model_takes_the_mtl_of_its_own_token_else_the_one_the_reference_finds() {
        let temp = scratch("follow_kit_sets");
        let mut files = junk(&[
            "Players/05 - A/pants_kitF.model",
            "Players/05 - A/pants_kit2.model",
            "Players/05 - A/pants_kitF.mtl",
            "Players/05 - A/pants_kit2.mtl",
            "Players/05 - A/socks_kit3.model",
            "Players/05 - A/scarf_kit3.model",
            "Common/cloth_kit1.mtl",
            "Common/cloth_kit3.mtl",
        ]);
        files.push((
            "Players/05 - A/face.xml",
            xml(&[
                ("./pants_kitN.model", "./pants_kitN.mtl"),
                ("./socks_kitN.model", "team_common_folder/cloth_kitN.mtl"),
                // The set has no kit 3.
                ("./scarf_kitN.model", "./pants_kitN.mtl"),
            ]),
        ));

        let found = followed("co Midcup Follow", PesVersion::Pes21, temp.path(), &files);

        assert_eq!(lines(&found), Vec::<String>::new());
        assert_eq!(
            pairs(&found),
            [
                (
                    "Players/05 - A/pants_kit2.model",
                    "Players/05 - A/pants_kit2.mtl"
                ),
                (
                    "Players/05 - A/pants_kitF.model",
                    "Players/05 - A/pants_kitF.mtl"
                ),
                (
                    "Players/05 - A/scarf_kit3.model",
                    "Players/05 - A/pants_kit2.mtl"
                ),
                ("Players/05 - A/socks_kit3.model", "Common/cloth_kit3.mtl"),
            ]
        );
    }

    #[test]
    fn a_mtl_below_a_common_subfolder_gets_one_link_in_each_folder_whose_model_takes_it() {
        let temp = scratch("follow_common_mtl");
        let mut files = junk(&[
            "Players/05 - A/hat.model",
            "Players/05 - A/scarf.model",
            "Players/05 - A/cape.model",
            "Players/05 - A/z.mtl",
            "Players/06 - B/hat.model",
            "Players/07 - C/hat.model",
            "Common/jessie/cloth.mtl",
            "Common/jessie/other.mtl",
            "Common/cloth.mtl",
            "Common/legs.model",
        ]);
        let below = "team_common_folder/jessie/cloth.mtl";
        let legs = "team_common_folder/legs.model";
        files.extend([
            (
                "Players/05 - A/face.xml",
                xml(&[
                    ("./hat.model", below),
                    ("./scarf.model", below),
                    ("./cape.model", "team_common_folder/cloth.mtl"),
                    // The model has the `.mtl` of its first entry.
                    (legs, "./z.mtl"),
                    (legs, "team_common_folder/jessie/other.mtl"),
                ]),
            ),
            (
                "Players/06 - B/face.xml",
                xml(&[
                    ("./hat.model", below),
                    (legs, "team_common_folder/jessie/other.mtl"),
                ]),
            ),
            // A link of his own brings it in.
            ("Players/07 - C/jessie/cloth.mtl.common", Vec::new()),
            ("Players/07 - C/face.xml", xml(&[("./hat.model", below)])),
        ]);

        let found = followed("co Midcup Follow", PesVersion::Pes21, temp.path(), &files);

        assert_eq!(lines(&found), Vec::<String>::new());
        let links: Vec<&str> = found
            .links
            .iter()
            .map(|(_, link)| link.path.as_str())
            .collect();
        assert_eq!(
            links,
            [
                "Players/05 - A/jessie/cloth.mtl.common",
                "Players/05 - A/legs.model.common",
                "Players/06 - B/jessie/cloth.mtl.common",
                "Players/06 - B/legs.model.common",
                "Players/06 - B/jessie/other.mtl.common",
            ]
        );
    }

    #[test]
    fn an_entry_naming_a_model_or_a_set_of_common_gets_one_link_and_its_mtl() {
        let temp = scratch("follow_common");
        let mut files = junk(&[
            "Players/05 - A/hat.model",
            "Players/05 - A/hat.mtl",
            "Players/05 - A/z.mtl",
            "Players/06 - B/hat.model",
            "Players/06 - B/hat.mtl",
            "Players/06 - B/z.mtl",
            "Common/pants_kit2.model",
            "Common/pants_kitF.model",
            "Common/pants_kit2.mtl",
            "Common/pants_kitF.mtl",
            "Common/jessie/socks_kit4.model",
            "Common/legs.model",
            "Common/legs.mtl",
            "Common/jessie/oral_Hand_L_win32.model",
            "Common/scarf_kit2.model",
            "Common/scarf_kitF.model",
            "Common/unnamed.model",
        ]);
        let set = "team_common_folder/oral_pants_kitN_*.model";
        let legs = "team_common_folder/legs.model";
        let hand = "team_common_folder/jessie/oral_hand_l_*.model";
        files.extend([
            (
                "Players/05 - A/face.xml",
                xml(&[
                    ("./hat.model", "./hat.mtl"),
                    // The fallback's own `.mtl`, not the lowest variant's.
                    (set, "team_common_folder/pants_kitN.mtl"),
                    ("team_common_folder/pants_kitN.model", "./z.mtl"),
                    ("team_common_folder/jessie/socks_kitN.model", "./z.mtl"),
                    // The model that the set's link loads, by its own name.
                    ("team_common_folder/jessie/socks_kit4.model", "./z.mtl"),
                    (legs, "team_common_folder/legs.mtl"),
                    (legs, "./z.mtl"),
                    (hand, "./z.mtl"),
                    // One kit's model named as it is stands for itself, not for its set.
                    ("team_common_folder/scarf_kit2.model", "./z.mtl"),
                ]),
            ),
            // A link of his own brings each in, and takes the entry's `.mtl`.
            ("Players/06 - B/pants_kitN.model.common", Vec::new()),
            ("Players/06 - B/legs.model.common", Vec::new()),
            (
                "Players/06 - B/face.xml",
                xml(&[
                    ("./hat.model", "./hat.mtl"),
                    (set, "./z.mtl"),
                    (legs, "./z.mtl"),
                ]),
            ),
        ]);

        let found = followed("co Midcup Follow", PesVersion::Pes21, temp.path(), &files);

        assert_eq!(lines(&found), Vec::<String>::new());
        let links: Vec<(&str, &str)> = found
            .links
            .iter()
            .map(|(folder, link)| (folder.as_str(), link.path.as_str()))
            .collect();
        assert_eq!(
            links,
            [
                ("Players/05 - A", "Players/05 - A/pants_kitN.model.common"),
                (
                    "Players/05 - A",
                    "Players/05 - A/jessie/socks_kitN.model.common"
                ),
                ("Players/05 - A", "Players/05 - A/legs.model.common"),
                (
                    "Players/05 - A",
                    "Players/05 - A/jessie/oral_Hand_L_win32.model.common"
                ),
                ("Players/05 - A", "Players/05 - A/scarf_kit2.model.common"),
            ]
        );
        assert_eq!(
            pairs(&found),
            [
                ("Players/05 - A/hat.model", "Players/05 - A/hat.mtl"),
                (
                    "Players/05 - A/jessie/oral_Hand_L_win32.model.common",
                    "Players/05 - A/z.mtl"
                ),
                (
                    "Players/05 - A/jessie/socks_kitN.model.common",
                    "Players/05 - A/z.mtl"
                ),
                ("Players/05 - A/legs.model.common", "Common/legs.mtl"),
                (
                    "Players/05 - A/pants_kitN.model.common",
                    "Common/pants_kitF.mtl"
                ),
                (
                    "Players/05 - A/scarf_kit2.model.common",
                    "Players/05 - A/z.mtl"
                ),
                ("Players/06 - B/hat.model", "Players/06 - B/hat.mtl"),
                ("Players/06 - B/legs.model.common", "Players/06 - B/z.mtl"),
                (
                    "Players/06 - B/pants_kitN.model.common",
                    "Players/06 - B/z.mtl"
                ),
            ]
        );
    }

    #[test]
    fn a_referee_s_xml_may_name_the_body_of_the_older_games_referee_template() {
        let temp = scratch("follow_referee");
        let mut files = junk(&["Players/Ref A/hat.model", "Players/Ref A/hat.mtl"]);
        let body = "team_common_folder/refkit/oral_arm_*.model";
        assert!(
            templates::referee_common_paths(Engine::PreFox)
                .contains(&"refkit/oral_arm_win32.model".to_owned())
        );
        files.push((
            "Players/Ref A/face.xml",
            xml(&[
                ("./hat.model", "./hat.mtl"),
                (body, "team_common_folder/refkit/refkit.mtl"),
            ]),
        ));

        files.push(("players.txt", b"01 Ref A\n".to_vec()));

        let found = followed("refs Midcup Follow", PesVersion::Pes21, temp.path(), &files);

        assert_eq!(lines(&found), Vec::<String>::new());
        assert_eq!(
            pairs(&found),
            [("Players/Ref A/hat.model", "Players/Ref A/hat.mtl")]
        );
    }
}
