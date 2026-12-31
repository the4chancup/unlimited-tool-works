//! `import-texports` (`spec/save_editor/README.md` "CLI"): a folder of Texports, the team files
//! that a cup's managers export from the game, read and imported into the open save, each onto
//! the team whose id it holds.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail};
use pes_savefile::interchange::team_toml::{ImportNote, TeamToml};
use pes_savefile::interchange::texport::Texport;
use pes_savefile::model::TeamEntry;
use rayon::prelude::*;
use studio_core::Message;

use crate::messages::{Code, import_note, message};
use crate::session::Session;
use crate::session::import_sections::{Sections, import_onto_copies};

/// One file of the folder, or a subfolder that cannot be opened.
pub(crate) struct Entry {
    /// Its path from the folder given.
    path: PathBuf,
    content: Content,
}

/// What a file of the folder holds.
enum Content {
    /// A Texport of the team with the id `team`.
    Texport { team: u32, document: Box<TeamToml> },
    /// The error of a file named as a Texport that cannot be read as one, of a Texport that
    /// gives no document, or of a file or subfolder that the system refuses to open.
    Unreadable(String),
    /// Anything else (a readme, a save).
    Other,
}

/// What an import did.
pub(crate) struct Outcome {
    /// Its findings, in the order they are printed: the teams imported by id, then the notes,
    /// then the files left out, both by path.
    pub(crate) lines: Vec<Message>,
    /// Whether at least one team was imported.
    pub(crate) any_imported: bool,
}

/// Every file of `folder` and its subfolders, at any depth, in the order of their paths. The
/// error is a refusal naming `folder`: it is not a folder, it cannot be read, or it holds
/// nothing but `Content::Other`.
pub(crate) fn read_folder(folder: &Path) -> anyhow::Result<Vec<Entry>> {
    let shown = folder.display();
    if !folder.exists() {
        bail!("{shown}: no such folder");
    }
    if !folder.is_dir() {
        bail!("{shown}: not a folder");
    }
    let (mut files, mut subfolders) = (Vec::new(), Vec::new());
    list(folder, Path::new(""), &mut files, &mut subfolders)
        .map_err(|error| anyhow!("{shown}: cannot read the folder ({error})"))?;
    let mut entries = Vec::new();
    while let Some(path) = subfolders.pop() {
        if let Err(error) = list(folder, &path, &mut files, &mut subfolders) {
            entries.push(Entry {
                path,
                content: Content::Unreadable(error.to_string()),
            });
        }
    }
    entries.par_extend(files.into_par_iter().map(|path| Entry {
        content: read(folder, &path),
        path,
    }));
    if entries
        .iter()
        .all(|entry| matches!(entry.content, Content::Other))
    {
        bail!("{shown}: no Texport in this folder or its subfolders (unpack zips first)");
    }
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(entries)
}

/// Adds what `subfolder`, a path from `folder`, holds to `files` and `subfolders`, as paths
/// from `folder` too. A link to a folder counts as a file, which then cannot be opened:
/// followed, a link back to a folder above it would never end.
fn list(
    folder: &Path,
    subfolder: &Path,
    files: &mut Vec<PathBuf>,
    subfolders: &mut Vec<PathBuf>,
) -> io::Result<()> {
    for entry in fs::read_dir(folder.join(subfolder))? {
        let entry = entry?;
        let path = subfolder.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            subfolders.push(path);
        } else {
            files.push(path);
        }
    }
    Ok(())
}

/// What the file at `path`, from `folder`, holds. Its name counts only when no Texport can be
/// read from it: it then says whether the file should have been one.
fn read(folder: &Path, path: &Path) -> Content {
    let bytes = match fs::read(folder.join(path)) {
        Ok(bytes) => bytes,
        Err(error) => return Content::Unreadable(error.to_string()),
    };
    let texport = match Texport::from_bytes(&bytes, None) {
        Ok(texport) => texport,
        Err(error) if is_named_as_texport(path) => return Content::Unreadable(error.to_string()),
        Err(_) => return Content::Other,
    };
    match texport.to_team_toml() {
        Ok(document) => Content::Texport {
            team: texport.team().id,
            document: Box::new(document),
        },
        Err(error) => Content::Unreadable(error.to_string()),
    }
}

/// Whether `path`'s file name is one the game gives a Texport: `<name>.ted` from PES 2018 on,
/// `TEXPORT00000000` before, to which people add words of their own.
fn is_named_as_texport(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let name = name.to_ascii_lowercase();
    name.ends_with(".ted") || name.starts_with("texport")
}

/// Imports the `chosen` sections of each Texport of `entries` onto its team, in the order of
/// the team ids, each checked against the save as the ones before it left it. Left out, with
/// a line that says why: the files of a team that the save lacks, those of a team that has
/// several, and those with a value that the save cannot take.
pub(crate) fn import(session: &mut Session, entries: &[Entry], chosen: Sections) -> Outcome {
    let mut teams: BTreeMap<u32, Vec<(&Path, &TeamToml)>> = BTreeMap::new();
    let mut left_out: Vec<(&Path, Message)> = Vec::new();
    for Entry { path, content } in entries {
        match content {
            Content::Texport { team, document } => {
                teams.entry(*team).or_default().push((path, document));
            }
            Content::Unreadable(error) => left_out.push((path, not_imported(path, error))),
            Content::Other => left_out.push((
                path,
                message(Code::TexportOtherFile, vec![("file", shown(path))]),
            )),
        }
    }
    let mut lines = Vec::new();
    let mut notes: Vec<(&Path, Message)> = Vec::new();
    for (id, files) in teams {
        let Some(team) = session.file().team(id).cloned() else {
            left_out.extend(files.iter().map(|(path, _)| {
                let context = vec![("team", id.to_string()), ("file", shown(path))];
                (*path, message(Code::TexportTeamNotInSave, context))
            }));
            continue;
        };
        let [(path, document)] = files[..] else {
            let paths: Vec<String> = files.iter().map(|(path, _)| shown(path)).collect();
            let context = vec![("team", id.to_string()), ("files", paths.join(", "))];
            left_out.push((files[0].0, message(Code::TexportTeamTwice, context)));
            continue;
        };
        match import_team(session, &team, document, chosen) {
            Ok(team_notes) => {
                let context = vec![("team", id.to_string()), ("file", shown(path))];
                lines.push(message(Code::TexportImported, context));
                notes.extend(team_notes.iter().map(|note| {
                    let mut line = import_note(note);
                    line.context.insert(0, ("file".to_owned(), shown(path)));
                    (path, line)
                }));
            }
            Err(error) => left_out.push((path, not_imported(path, &error.to_string()))),
        }
    }
    let any_imported = !lines.is_empty();
    for mut group in [notes, left_out] {
        // Stable, so the notes of one file stay in the import's order.
        group.sort_by_key(|(path, _)| *path);
        lines.extend(group.into_iter().map(|(_, line)| line));
    }
    Outcome {
        lines,
        any_imported,
    }
}

/// Imports `document` onto `team` as the window does, and returns the notes. A value that the
/// save cannot take is an error, and the team stays as it is.
fn import_team(
    session: &mut Session,
    team: &TeamEntry,
    document: &TeamToml,
    chosen: Sections,
) -> anyhow::Result<Vec<ImportNote>> {
    let opened = session
        .baseline_team(team.id)
        .expect("the session kept a baseline of every team");
    let imported = import_onto_copies(session.file(), team, opened, document, chosen)?;
    session.file().check_team_manager(&imported.team)?;
    session.import_entries(imported.players, vec![imported.team]);
    Ok(imported.notes)
}

/// The error line of the file at `path`.
fn not_imported(path: &Path, error: &str) -> Message {
    message(
        Code::TexportNotImported,
        vec![("file", shown(path)), ("error", error.to_owned())],
    )
}

/// `path` as the lines spell it.
fn shown(path: &Path) -> String {
    path.display().to_string()
}

#[cfg(test)]
mod tests {
    use std::path::{MAIN_SEPARATOR_STR, PathBuf};

    use pes_savefile::fixture_save;
    use pes_version::PesVersion;

    use crate::test_support::sent_texport::{
        LAST_TEAM, file_bytes, sent, texport, without_last_team,
    };
    use crate::test_support::{cli_run, cli_stdout, scratch};

    use super::*;

    /// Cup teams of every fixture save: `/3/`, `/a/` and `/co/`.
    const THREE: u32 = 701;
    const A: u32 = 702;
    const CO: u32 = 714;

    /// `test`'s scratch folder, with `save` as its `EDIT` and `files` (path and bytes) in its
    /// folder `sent`.
    fn folder(test: &str, save: &[u8], files: &[(&str, &[u8])]) -> PathBuf {
        let dir = scratch(test);
        std::fs::write(dir.join("EDIT"), save).unwrap();
        for (path, bytes) in files {
            let path = dir.join("sent").join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        }
        dir
    }

    /// The arguments that import `dir`'s folder `sent` into its `EDIT`, written to `out`.
    fn args(dir: &Path, out: &str) -> Vec<String> {
        let path = |name: &str| dir.join(name).to_str().unwrap().to_owned();
        vec![
            "import-texports".to_owned(),
            path("sent"),
            "--base".to_owned(),
            path("EDIT"),
            "--out".to_owned(),
            path(out),
        ]
    }

    /// The lines that importing `dir`'s folder prints, each path in them written with `/`.
    fn printed(dir: &Path) -> Vec<String> {
        let args = args(dir, "OUT");
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        cli_stdout(dir, &args)
            .lines()
            .map(|line| line.replace(MAIN_SEPARATOR_STR, "/"))
            .collect()
    }

    /// Team `id` of `version`'s fixture save as the bytes of a Texport.
    fn texport_of(version: PesVersion, id: u32) -> Vec<u8> {
        file_bytes(&texport(&sent(version, id, "/sent/"), id))
    }

    /// A name says that a file should be a Texport by its end, `.ted`, or by its start,
    /// `TEXPORT`, whatever the case. Only then is a file that holds none an error.
    #[test]
    fn a_name_makes_an_error_of_a_file_that_holds_no_texport() {
        let files = ["a.ted.txt", "my texport", "ted", "texport1", "x.TED"]
            .map(|name| (name, &b"text"[..]));
        let dir = folder("texports_names", &fixture_save(PesVersion::Pes21), &files);
        let other = |file| format!("- Warning texport_other_file (file={file})");
        let unread = |file| {
            format!("- Error texport_not_imported (file={file}, error=not a recognized texport)")
        };
        assert_eq!(
            printed(&dir),
            [
                other("a.ted.txt"),
                other("my texport"),
                other("ted"),
                unread("texport1"),
                unread("x.TED"),
            ]
        );
    }

    /// The teams are listed in the order of their ids, then the notes and then the files left
    /// out, both in the order of the paths, where a folder's files come before a file whose
    /// name goes on from the folder's.
    #[test]
    fn notes_and_files_left_out_are_in_the_order_of_their_paths() {
        let noted = |id| {
            let mut texport = texport(&sent(PesVersion::Pes19, id, "/sent/"), id);
            texport.players_mut()[0].motion.goal_celebration_1 = 200;
            file_bytes(&texport)
        };
        let a = texport_of(PesVersion::Pes21, A);
        let dir = folder(
            "texports_order",
            &without_last_team(PesVersion::Pes21),
            &[
                ("0.ted", b"text"),
                ("1/co", &noted(CO)),
                ("1.b", &noted(THREE)),
                ("2/a", &a),
                ("2.b", b"text"),
                ("3.ted", b"text"),
                ("4", &texport_of(PesVersion::Pes21, LAST_TEAM)),
                ("5/a", &a),
                ("5.b", b"text"),
            ],
        );
        let note = "path=players.01.appearance.motion.goal_celebration_1, from=200, to=162";
        assert_eq!(
            printed(&dir),
            [
                format!("- Info texport_imported (team={THREE}, file=1.b)"),
                format!("- Info texport_imported (team={CO}, file=1/co)"),
                format!("- Warning import_value_capped (file=1/co, {note})"),
                format!("- Warning import_value_capped (file=1.b, {note})"),
                "- Error texport_not_imported (file=0.ted, error=not a recognized texport)"
                    .to_owned(),
                format!("- Error texport_team_twice (team={A}, files=2/a, 5/a)"),
                "- Warning texport_other_file (file=2.b)".to_owned(),
                "- Error texport_not_imported (file=3.ted, error=not a recognized texport)"
                    .to_owned(),
                format!("- Error texport_team_not_in_save (team={LAST_TEAM}, file=4)"),
                "- Warning texport_other_file (file=5.b)".to_owned(),
            ]
        );
    }

    /// Every file of a team is named on the one line, and files of a team the save lacks have
    /// a line each, however many they are.
    #[test]
    fn three_files_of_one_team_are_one_line_and_of_a_missing_team_one_each() {
        let a = texport_of(PesVersion::Pes21, A);
        let last = texport_of(PesVersion::Pes21, LAST_TEAM);
        let dir = folder(
            "texports_three",
            &without_last_team(PesVersion::Pes21),
            &[
                ("a1", &a),
                ("a2", &a),
                ("a3", &a),
                ("last1", &last),
                ("last2", &last),
            ],
        );
        assert_eq!(
            printed(&dir),
            [
                format!("- Error texport_team_twice (team={A}, files=a1, a2, a3)"),
                format!("- Error texport_team_not_in_save (team={LAST_TEAM}, file=last1)"),
                format!("- Error texport_team_not_in_save (team={LAST_TEAM}, file=last2)"),
            ]
        );
    }

    /// Two files name one manager whom no team of the save has: the first team takes him, so
    /// the second file is left out.
    #[test]
    fn a_manager_taken_by_an_earlier_file_is_no_longer_free() {
        let with_the_free_manager = |id, name| {
            let mut texport = texport(&sent(PesVersion::Pes21, id, name), id);
            texport.team_mut().manager_id = Some(LAST_TEAM);
            file_bytes(&texport)
        };
        let dir = folder(
            "texports_manager_taken",
            &without_last_team(PesVersion::Pes21),
            &[
                ("a", &with_the_free_manager(A, "/a/ B")),
                ("three", &with_the_free_manager(THREE, "/3/ B")),
            ],
        );
        assert_eq!(
            printed(&dir),
            [
                format!("- Info texport_imported (team={THREE}, file=three)"),
                "- Error texport_not_imported (file=a, error=701 /3/ B and 702 /a/ B have the \
                 same Manager ID, 920: give each team its own)"
                    .to_owned(),
            ]
        );
    }

    /// A file the system refuses to read is an error whatever its name, since nobody can tell
    /// what it holds, and a folder with only such a file is not refused.
    #[test]
    fn a_file_that_cannot_be_opened_is_an_error_whatever_its_name() {
        let dir = folder(
            "texports_unopened",
            &fixture_save(PesVersion::Pes21),
            &[("sub/readme.txt", b"text")],
        );
        let file = dir.join("sent/sub/readme.txt");
        #[cfg(windows)]
        let _held = {
            use std::os::windows::fs::OpenOptionsExt;
            // Shared with no one until it is dropped, as by a program that locks it.
            std::fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&file)
                .unwrap()
        };
        #[cfg(unix)]
        {
            // A link whose target is gone fails to open for every user, root included.
            std::fs::remove_file(&file).unwrap();
            std::os::unix::fs::symlink("gone", &file).unwrap();
        }
        let error = std::fs::read(&file).expect_err("premise: the file cannot be read");
        assert_eq!(
            printed(&dir),
            [format!(
                "- Error texport_not_imported (file=sub/readme.txt, error={error})"
            )]
        );
    }

    /// A subfolder the system refuses to open is an error that names it, since the Texports in
    /// it are left out, and those of the other subfolders are still imported.
    #[test]
    fn a_subfolder_that_cannot_be_opened_is_an_error() {
        let a = texport_of(PesVersion::Pes21, A);
        let three = texport_of(PesVersion::Pes21, THREE);
        let dir = folder(
            "texports_closed_subfolder",
            &fixture_save(PesVersion::Pes21),
            &[("also/three", &three), ("closed/a", &a)],
        );
        let closed = dir.join("sent/closed");
        #[cfg(windows)]
        let _held = {
            use std::os::windows::fs::OpenOptionsExt;
            // `FILE_FLAG_BACKUP_SEMANTICS`, without which Windows opens no folder.
            const OPENS_FOLDERS: u32 = 0x0200_0000;
            // Shared with no one until it is dropped, as by a program that locks it.
            std::fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .custom_flags(OPENS_FOLDERS)
                .open(&closed)
                .unwrap()
        };
        #[cfg(unix)]
        let set_mode = |mode| {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        #[cfg(unix)]
        set_mode(0o000);
        let refused = std::fs::read_dir(&closed).map(|_| ());
        let printed = printed(&dir);
        // Opened again before anything can fail, or the scratch folder could not be removed.
        #[cfg(unix)]
        set_mode(0o755);
        let error = refused.expect_err("premise: the subfolder cannot be opened");
        assert_eq!(
            printed,
            [
                format!("- Info texport_imported (team={THREE}, file=also/three)"),
                format!("- Error texport_not_imported (file=closed, error={error})"),
            ]
        );
    }

    /// `--out` naming a folder fails the write: exit 3, and no line of what was imported.
    #[test]
    fn a_failed_write_prints_no_line() {
        let dir = folder(
            "texports_failed_write",
            &fixture_save(PesVersion::Pes21),
            &[("a", &texport_of(PesVersion::Pes21, A))],
        );
        assert_eq!(printed(&dir).len(), 1, "premise: the import prints a line");
        std::fs::create_dir(dir.join("OUT_DIR")).unwrap();
        let args = args(&dir, "OUT_DIR");
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let (result, events) = cli_run(&dir, &args);
        assert_eq!(result.unwrap_err().exit_code, 3);
        assert_eq!(events.iter().count(), 0);
    }
}
