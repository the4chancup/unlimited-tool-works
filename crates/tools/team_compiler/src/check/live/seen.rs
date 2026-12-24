//! What a check saw of the exports, and which of them the next one reads.

use std::collections::BTreeSet;
use std::path::PathBuf;

use teams_list::{TeamName, TeamsList};

use crate::reader::{Route, Routed, SourceRevision};

/// What a check saw of the exports, which the next one compares with what it sees itself. A
/// check still going has one per step, in which the exports it has yet to read count as changed
/// ([`Seen::with_unread`]).
#[derive(Clone)]
pub(super) struct Seen {
    pub(super) exports: Vec<SeenExport>,
    pub(super) teams_list: TeamsList,
    /// Whether an enabled referee export was among them (`reader::holds_referees`).
    referees: bool,
}

/// What makes the row of one export depend on another: the exports sharing a tie are read and
/// checked together.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Tie {
    /// The team: two exports of one refuse each other.
    Team(TeamName),
    /// Holding a collar (`Routed::holds_collar`): only the first of the exports replacing a
    /// stock collar keeps it.
    Collars,
}

/// The ties of an export of `team` that `holds_collar` or not. An export with neither has none.
fn ties(team: Option<&TeamName>, holds_collar: bool) -> BTreeSet<Tie> {
    let team = team.map(|team| Tie::Team(team.clone()));
    team.into_iter()
        .chain(holds_collar.then_some(Tie::Collars))
        .collect()
}

/// `reached` with the ties of every export that shares one with it, directly or through another
/// export; `exports` are the ties of each.
fn joined(mut reached: BTreeSet<Tie>, exports: &[BTreeSet<Tie>]) -> BTreeSet<Tie> {
    loop {
        let before = reached.len();
        for ties in exports {
            if !ties.is_disjoint(&reached) {
                reached.extend(ties.iter().cloned());
            }
        }
        if reached.len() == before {
            return reached;
        }
    }
}

/// `routed` in one group per set of exports their ties join ([`Tie`]), in the order of each
/// group's first export; the order inside a group stays that of `routed`. What each shows is
/// known only once its whole group is checked. An export with no tie is a group of its own, and
/// so is one not headed for validation (a disabled one): it refuses no other of its team.
pub(super) fn tied_groups(mut routed: Vec<Routed>) -> Vec<Vec<Routed>> {
    let ties_of = |routed: &Routed| {
        let team = routed.source.team_name.as_ref();
        let validated = matches!(routed.route, Route::Validate { .. });
        ties(team.filter(|_| validated), routed.holds_collar())
    };
    let all: Vec<BTreeSet<Tie>> = routed.iter().map(ties_of).collect();
    let mut groups = Vec::new();
    while !routed.is_empty() {
        let first = routed.remove(0);
        let reached = joined(ties_of(&first), &all);
        let (tied, others) = routed
            .into_iter()
            .partition::<Vec<_>, _>(|routed| !ties_of(routed).is_disjoint(&reached));
        groups.push(std::iter::once(first).chain(tied).collect());
        routed = others;
    }
    groups
}

/// An export as a check saw it.
#[derive(Clone)]
pub(super) struct SeenExport {
    path: PathBuf,
    /// Its folder's or archive's name, which is its row's key.
    pub(super) file_name: String,
    team: Option<TeamName>,
    /// Whether it held a collar (`Routed::holds_collar`).
    holds_collar: bool,
    /// What it looked like when the check listed it. `None` when it could not be listed, or
    /// while the check has yet to read it: the next check reads it either way.
    revision: Option<SourceRevision>,
}

impl SeenExport {
    fn ties(&self) -> BTreeSet<Tie> {
        ties(self.team.as_ref(), self.holds_collar)
    }
}

impl Seen {
    pub(super) fn new(routed: &[Routed], teams_list: &TeamsList, referees: bool) -> Seen {
        let exports = routed
            .iter()
            .map(|routed| SeenExport {
                path: routed.source.path.clone(),
                file_name: routed.source.file_name.clone(),
                team: routed.source.team_name.clone(),
                holds_collar: routed.holds_collar(),
                revision: routed.revision.clone(),
            })
            .collect();
        Seen {
            exports,
            teams_list: teams_list.clone(),
            referees,
        }
    }

    /// The same, with no revision for the exports whose file name is `unread`: their rows do not
    /// show what they hold now.
    pub(super) fn with_unread(&self, unread: impl Fn(&str) -> bool) -> Seen {
        let mut seen = self.clone();
        for export in &mut seen.exports {
            if unread(&export.file_name) {
                export.revision = None;
            }
        }
        seen
    }
}

/// The keys of the rows of the exports a check that sees `now` reads, when the last check saw
/// `last`. Every export when there is no last check, or when an enabled referee export came or
/// went since: a check passes over the installed refs CPK while there is one. Otherwise an
/// export is read when
///
/// - the last check did not see it as it is now, did not get to read it, or could not list it;
/// - its team has another ID in the teams list, or lost or gained its ID there;
/// - it shares a tie with one of those, or with an export that is gone ([`Tie`]), directly or
///   through another export: each one's row depends on the other. The ties an export had when
///   the last check saw it count beside those it has now.
pub(super) fn exports_to_read(last: Option<&Seen>, now: &Seen) -> BTreeSet<String> {
    let Some(last) = last.filter(|last| last.referees == now.referees) else {
        return now
            .exports
            .iter()
            .map(|export| export.file_name.clone())
            .collect();
    };
    let gone = last
        .exports
        .iter()
        .filter(|export| !now.exports.iter().any(|other| other.path == export.path));
    let mut reached: BTreeSet<Tie> = gone.flat_map(SeenExport::ties).collect();
    let mut to_read = BTreeSet::new();
    for export in &now.exports {
        let before = last.exports.iter().find(|other| other.path == export.path);
        let unchanged = export.revision.is_some()
            && before.is_some_and(|before| before.revision == export.revision);
        let same_id = export
            .team
            .as_ref()
            .is_none_or(|team| last.teams_list.id_of(team) == now.teams_list.id_of(team));
        if !(unchanged && same_id) {
            to_read.insert(export.file_name.clone());
            reached.extend(export.ties());
            reached.extend(before.into_iter().flat_map(SeenExport::ties));
        }
    }
    let all: Vec<BTreeSet<Tie>> = now.exports.iter().map(SeenExport::ties).collect();
    let reached = joined(reached, &all);
    for (export, ties) in now.exports.iter().zip(&all) {
        if !ties.is_disjoint(&reached) {
            to_read.insert(export.file_name.clone());
        }
    }
    to_read
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::time::Duration;

    use super::*;
    use crate::reader;
    use crate::testing::scratch;

    /// The teams list the cases below start from: /v/ is not on it.
    const TEAMS: &str = "ID\tName\n702\t/a/\n714\t/co/\n792\t/egg/\n";

    /// Writes `text` to `path` under `root`, its folders created.
    fn write(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// Copies the archive fixture `name` to `/co/`'s archive under `root`.
    fn copy_archive(root: &Path, name: &str) {
        let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sources");
        fs::copy(sources.join(name), root.join("co Midcup Map.zip")).unwrap();
    }

    /// Writes `text` to /egg/'s roster under `root`, its modified time the old one moved by
    /// `moved`.
    fn edit_roster(root: &Path, text: &str, moved: Duration) {
        let path = root.join("egg Midcup Tracer/players.txt");
        let modified = fs::metadata(&path).unwrap().modified().unwrap() + moved;
        fs::write(&path, text).unwrap();
        let file = fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(modified).unwrap();
    }

    /// What a check of the exports in `root` sees, with the teams list `teams`.
    fn seen(root: &Path, teams: &str) -> Seen {
        let sources = reader::discover(root, &[]).unwrap().sources;
        let referees = reader::holds_referees(&sources);
        let teams = TeamsList::parse(teams).unwrap();
        Seen::new(&reader::route(sources), &teams, referees)
    }

    /// Asserts that `change`, made to the exports the cases share (two of /a/, one each of /co/, an
    /// archive, /egg/ and /v/, and two of no team) after `before` was, has the next check read
    /// `expected`, that check's teams list being `teams`. A name of separators alone gives no team.
    /// `case` names the scratch folder too.
    fn reads_after(
        case: &str,
        before: fn(&Path),
        change: fn(&Path),
        teams: &str,
        expected: &[&str],
    ) {
        let temp = scratch(&format!("live_reads {case}"));
        let root = temp.path();
        let (one, two) = ("a Midcup One", "a Midcup Two");
        for export in [one, two, "egg Midcup Tracer", "v Midcup Spring", "-", "_"] {
            write(root, &format!("{export}/players.txt"), "01 A");
        }
        copy_archive(root, "co Midcup Spring.zip");
        before(root);
        let last = seen(root, TEAMS);
        change(root);
        let read = exports_to_read(Some(&last), &seen(root, teams));
        assert_eq!(read.iter().collect::<Vec<_>>(), expected, "{case}");
    }

    /// The premise of a case: nothing done to the scene.
    fn nothing(_: &Path) {}

    #[test]
    fn a_check_reads_an_export_that_no_longer_looks_as_it_did() {
        let egg = ["egg Midcup Tracer"].as_slice();
        let after = |case, change, expected| reads_after(case, nothing, change, TEAMS, expected);
        after("nothing", nothing, &[]);
        let longer = |root: &Path| edit_roster(root, "01 AB", Duration::ZERO);
        after("a file's size", longer, egg);
        let later = |root: &Path| edit_roster(root, "01 B", Duration::from_secs(10));
        after("a file's time", later, egg);
        let kit = |root: &Path| fs::create_dir_all(root.join("egg Midcup Tracer/p2")).unwrap();
        after("an empty folder", kit, egg);
        let archive = |root: &Path| copy_archive(root, "egg Midcup Tracer.zip");
        after("an archive replaced", archive, &["co Midcup Map.zip"]);
        let rename = |root: &Path| {
            fs::rename(root.join("egg Midcup Tracer"), root.join("egg Full Cup")).unwrap();
        };
        after("renamed", rename, &["egg Full Cup"]);
        let no_team = |root: &Path| write(root, "-/notes.txt", "a note");
        after("one of two with no team", no_team, &["-"]);
        let broken = |root: &Path| write(root, "cm Midcup Map.zip", "no zip");
        let unlisted = &["cm Midcup Map.zip"];
        reads_after("never listed", broken, nothing, TEAMS, unlisted);
    }

    #[test]
    fn a_check_reads_the_exports_of_one_team_together() {
        let both = ["a Midcup One", "a Midcup Two"].as_slice();
        let after = |case, change, expected| reads_after(case, nothing, change, TEAMS, expected);
        let edit = |root: &Path| write(root, "a Midcup Two/notes.txt", "a note");
        after("one edited", edit, both);
        let delete = |root: &Path| fs::remove_dir_all(root.join("a Midcup Two")).unwrap();
        after("one gone", delete, &["a Midcup One"]);
        let copy_in = |root: &Path| write(root, "a Full Cup/players.txt", "01 A");
        after(
            "one copied in",
            copy_in,
            &["a Full Cup", "a Midcup One", "a Midcup Two"],
        );
    }

    /// Gives a collar to one of /a/'s two exports and to /v/'s.
    fn two_collars(root: &Path) {
        for export in ["a Midcup Two", "v Midcup Spring"] {
            write(root, &format!("{export}/Collars/collar_13.fmdl"), "a model");
        }
    }

    // /a/'s other export holds no collar, but is read with the one that does.
    #[test]
    fn a_check_reads_the_exports_holding_a_collar_together_with_the_others_of_their_teams() {
        let holders = ["a Midcup One", "a Midcup Two", "v Midcup Spring"].as_slice();
        let after =
            |case, change, expected| reads_after(case, two_collars, change, TEAMS, expected);
        let edit = |root: &Path| write(root, "v Midcup Spring/notes.txt", "a note");
        after("a holder edited", edit, holders);
        let teammate = |root: &Path| write(root, "a Midcup One/notes.txt", "a note");
        after("a holder's teammate edited", teammate, holders);
        let new_teammate = |root: &Path| write(root, "v Midcup Tour/players.txt", "01 A");
        let with_tour = [holders, &["v Midcup Tour"]].concat();
        after("a holder's teammate copied in", new_teammate, &with_tour);
        let gone = |root: &Path| fs::remove_dir_all(root.join("v Midcup Spring")).unwrap();
        after("a holder gone", gone, &holders[..2]);
        let taken_out =
            |root: &Path| fs::remove_dir_all(root.join("v Midcup Spring/Collars")).unwrap();
        after("a collar taken out", taken_out, holders);
        let disabled = |root: &Path| write(root, "v Midcup Spring/NO_USE", "");
        after("a holder disabled", disabled, holders);
        let put_in = |root: &Path| write(root, "egg Midcup Tracer/Collars/collar_9.fmdl", "one");
        let with_egg = [&holders[..2], &["egg Midcup Tracer"], &holders[2..]].concat();
        after("a collar put in", put_in, &with_egg);
        let no_holder = |root: &Path| edit_roster(root, "01 AB", Duration::ZERO);
        after("another edited", no_holder, &["egg Midcup Tracer"]);
    }

    #[test]
    fn the_exports_that_ties_join_are_one_group_in_their_own_order() {
        let temp = scratch("live_tied_groups");
        let root = temp.path();
        for export in [
            "-",
            "_",
            "a Midcup Off",
            "a Midcup One",
            "a Midcup Two",
            "egg Midcup Tracer",
            "v Midcup Spring",
        ] {
            write(root, &format!("{export}/players.txt"), "01 A");
        }
        write(root, "a Midcup Off/NO_USE", "");
        two_collars(root);
        let routed = reader::route(reader::discover(root, &[]).unwrap().sources);
        let names = |group: Vec<Routed>| -> Vec<String> {
            let names = group.into_iter().map(|routed| routed.source.file_name);
            names.collect()
        };
        let groups: Vec<Vec<String>> = tied_groups(routed).into_iter().map(names).collect();
        assert_eq!(
            groups,
            [
                vec!["-"],
                vec!["_"],
                vec!["a Midcup Off"],
                vec!["a Midcup One", "a Midcup Two", "v Midcup Spring"],
                vec!["egg Midcup Tracer"],
            ]
        );
    }

    #[test]
    fn a_check_reads_the_exports_of_a_team_whose_id_changed() {
        let with = |case, teams, expected| reads_after(case, nothing, nothing, teams, expected);
        let gained = "ID\tName\n702\t/a/\n705\t/v/\n714\t/co/\n792\t/egg/\n";
        with("v gained one", gained, &["v Midcup Spring"]);
        let lost = "ID\tName\n714\t/co/\n792\t/egg/\n";
        with("a lost its own", lost, &["a Midcup One", "a Midcup Two"]);
        let moved = "ID\tName\n702\t/a/\n714\t/co/\n713\t/egg/\n";
        with("egg has another", moved, &["egg Midcup Tracer"]);
        let holders = &["a Midcup One", "a Midcup Two", "v Midcup Spring"];
        reads_after(
            "a collar's holder gained one",
            two_collars,
            nothing,
            gained,
            holders,
        );
    }

    #[test]
    fn a_check_reads_every_export_when_the_enabled_referees_come_or_go() {
        let cup = |root: &Path| write(root, "refs Cup/players.txt", "01 A");
        let old = |root: &Path| write(root, "refs Old/players.txt", "01 A");
        let disable = |root: &Path| write(root, "refs Cup/NO_USE", "");
        let every = [
            "-",
            "_",
            "a Midcup One",
            "a Midcup Two",
            "co Midcup Map.zip",
            "egg Midcup Tracer",
            "v Midcup Spring",
        ];
        let with_cup: Vec<&str> = [&every[..6], &["refs Cup"], &every[6..]].concat();
        reads_after("come", nothing, cup, TEAMS, &with_cup);
        let delete = |root: &Path| fs::remove_dir_all(root.join("refs Cup")).unwrap();
        reads_after("gone", cup, delete, TEAMS, &every);
        reads_after("disabled", cup, disable, TEAMS, &with_cup);

        let come_disabled = |root: &Path| write(root, "refs Cup/NO_USE", "");
        let alone = &["refs Cup"];
        reads_after("a disabled one come", nothing, come_disabled, TEAMS, alone);
        let both = |root: &Path| {
            write(root, "refs Cup/players.txt", "01 A");
            write(root, "refs Old/players.txt", "01 A");
        };
        let two = &["refs Cup", "refs Old"];
        reads_after("a second one come", cup, old, TEAMS, two);
        reads_after("one of two disabled", both, disable, TEAMS, two);
    }

    #[test]
    fn the_first_check_reads_every_export() {
        let temp = scratch("live_first_check");
        write(temp.path(), "a Midcup One/players.txt", "01 A");
        write(temp.path(), "refs Off/NO_USE", "");
        let read = exports_to_read(None, &seen(temp.path(), TEAMS));
        assert_eq!(
            read.iter().collect::<Vec<_>>(),
            ["a Midcup One", "refs Off"]
        );
    }
}
