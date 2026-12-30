//! Texports as a cup's managers send them, made from a fixture save's own teams, and a save
//! that lacks one of them. Shared by the crate's unit tests and its command-line tests
//! (`tests/common`).

use pes_savefile::container::SaveContainer;
use pes_savefile::interchange::texport::Texport;
use pes_savefile::schema::schema_for;
use pes_savefile::{EditFile, fixture_save};
use pes_version::PesVersion;

/// The salt the files made here are encrypted under.
const SALT: [u8; 320] = [7; 320];

/// The last team of the PES 2017 and PES 2021 fixture saves, which `without_last_team` takes
/// out. It is its own manager's id too, as every cup team's is.
pub const LAST_TEAM: u32 = 920;

/// `version`'s fixture save with team `id` edited, as its manager has it in his own save: the
/// team and its first player renamed `name`, that player's shirt number, height and neck
/// changed, and the first preset's support range. No value is the fixture's.
pub fn sent(version: PesVersion, id: u32, name: &str) -> EditFile {
    let mut file = EditFile::from_bytes(&fixture_save(version)).expect("the fixture save reads");
    let team = file.team_mut(id).expect("the fixture holds the team");
    assert_ne!(team.name, name, "premise: the team has another name");
    team.name = name.to_owned();
    team.edit_flags.name = true;
    let number = &mut team.roster[0].number;
    *number = if *number == 77 { 78 } else { 77 };
    let range = &mut team.tactics.presets[0].sliders.support_range;
    *range = if *range == 7 { 8 } else { 7 };
    let first = team.roster[0].player_id;
    let player = file.player_mut(first).expect("the first slot is filled");
    assert_ne!(player.name, name, "premise: the player has another name");
    player.name = name.to_owned();
    player.edit_flags.player = true;
    let height = &mut player.basic.height;
    *height = if *height == 180 { 181 } else { 180 };
    let neck = &mut player.appearance.neck_length;
    *neck = if *neck == 9 { 10 } else { 9 };
    file
}

/// Team `id` of `file` as a Texport of the save's version.
pub fn texport(file: &EditFile, id: u32) -> Texport {
    let team = file.team(id).expect("the save holds the team");
    let players: Vec<_> = team
        .roster
        .iter()
        .filter(|slot| slot.player_id != 0)
        .map(|slot| {
            let player = file.player(slot.player_id).expect("a player of the save");
            let record = file.player_record(slot.player_id).expect("his record");
            (player, record)
        })
        .collect();
    let records = file.team_records(id).expect("the team's records");
    Texport::new(file.version(), team, &records, &players, file.serial())
        .expect("the Texport is made")
}

/// `texport` as the bytes of its file.
pub fn file_bytes(texport: &Texport) -> Vec<u8> {
    texport.to_bytes(&SALT).expect("the Texport encodes")
}

/// `version`'s fixture save (PES 2017 or 2021) without its last team, `LAST_TEAM`, whose
/// manager stays: the save lacks a team, and has a manager that no team has.
pub fn without_last_team(version: PesVersion) -> Vec<u8> {
    let mut container = SaveContainer::decrypt(&fixture_save(version)).expect("it decrypts");
    let schema = schema_for(version);
    for section in [&schema.teams, &schema.rosters, &schema.tactics] {
        let count = &mut container.payload[section.count_offset..section.count_offset + 2];
        let teams = u16::from_le_bytes([count[0], count[1]]);
        count.copy_from_slice(&(teams - 1).to_le_bytes());
    }
    let bytes = container.to_bytes(&SALT).expect("the save encodes");
    let file = EditFile::from_bytes(&bytes).expect("the save reads");
    assert!(
        file.team(LAST_TEAM).is_none(),
        "premise: the save lacks {LAST_TEAM}"
    );
    let mut team = file.teams()[0].clone();
    team.manager_id = Some(LAST_TEAM);
    file.check_team_manager(&team)
        .expect("premise: the save has the manager, and no team has him");
    bytes
}
