use super::*;

/// PES 2021's fixture player 70105, and the entry that holds what the save has of him.
fn fixture_player() -> (PlayerEntry, PatchPlayer) {
    let (save, _) = open(PesVersion::Pes21);
    let player = save.player(70105).expect("the fixture has the player");
    let entry = PatchPlayer::from_player(player).expect("a stored player");
    (player.clone(), entry)
}

/// On every version the entry has what the save has of him, his base copy left out, and it is
/// whole: written to him by a patch, it changes none of those values.
#[test]
fn an_entry_from_a_player_holds_his_values_as_the_save_has_them() {
    for version in FIXTURES {
        let (mut save, _) = open(version);
        let player = save.player_mut(70105).expect("the fixture has the player");
        player.name = "Snuffy".to_string();
        player.shirt_name = "SNUFFY".to_string();
        player.appearance.boots_id = 643;
        player.appearance.gloves_id = u32::from(MODEL_ID_MAX);
        player.appearance.base_copy_id = 101334;
        player.motion.free_kick = 4;

        let entry = PatchPlayer::from_player(player).expect("a stored player");

        assert_eq!(entry.name.as_deref(), Some("Snuffy"), "{version:?}");
        assert_eq!(entry.shirt_name.as_deref(), Some("SNUFFY"), "{version:?}");
        assert_eq!(entry.boots_id, Some(643), "{version:?}");
        assert_eq!(entry.gloves_id, Some(MODEL_ID_MAX), "{version:?}");
        assert_eq!(entry.base_copy_id, None, "{version:?}");
        let look = entry.appearance.clone().expect("his look");
        assert_eq!(look.motion.free_kick, Some(4), "{version:?}");
        let players = BTreeMap::from([(5, entry.clone())]);
        patch_at(version, vec![team(701, players)])
            .apply(&mut save)
            .unwrap_or_else(|err| panic!("{version:?}: {err}"));
        let player = save.player(70105).expect("still there");
        assert_eq!(
            PatchPlayer::from_player(player).expect("a stored player"),
            entry,
            "{version:?}"
        );
    }
}

/// Saves can hold a celebration past the game's own range, as PES 2016's cup save does. It
/// stays in the entry, so that a value written over it still differs.
#[test]
fn an_entry_from_a_player_keeps_a_value_past_its_keys_range() {
    let (mut player, inside) = fixture_player();
    player.motion.goal_celebration_2 = 183;
    let refused = PlayerSettings::from_player(&player).expect_err("past the range");
    assert!(
        matches!(refused, SettingsError::OutOfRange { value: 183, .. }),
        "the premise: {refused:?}"
    );

    let entry = PatchPlayer::from_player(&player).expect("a stored player");

    let look = entry.appearance.as_ref().expect("his look");
    assert_eq!(look.motion.goal_celebration_2, Some(183));
    assert_eq!(
        entry.differing_keys(&inside, PesVersion::Pes21),
        [PatchKey::Appearance(SettingKey::GoalCelebration2)]
    );
}

#[test]
fn an_entry_from_a_player_refuses_an_id_too_wide_for_its_key() {
    let (player, _) = fixture_player();
    let mut boots = player.clone();
    boots.appearance.boots_id = 16384;
    let mut gloves = player;
    gloves.appearance.gloves_id = 16384;
    for (player, name) in [(boots, "boots_id"), (gloves, "gloves_id")] {
        match PatchPlayer::from_player(&player) {
            Err(SettingsError::OutOfRange { key, value, .. }) => {
                assert_eq!((key.as_str(), value), (name, 16384));
            }
            other => panic!("{name}: {other:?}"),
        }
    }
}

/// Each value alone is the one key that differs, whichever of the two entries is asked, and the
/// base copy is none.
#[test]
fn differing_keys_names_each_value_that_differs() {
    let (_, entry) = fixture_player();
    assert_eq!(entry.differing_keys(&entry, PesVersion::Pes21), []);
    type Change = fn(&mut PatchPlayer);
    let cases: [(Change, &[PatchKey]); 7] = [
        (|to| to.name = Some("Pepe".to_string()), &[PatchKey::Name]),
        (
            |to| to.shirt_name = Some("PEPE".to_string()),
            &[PatchKey::ShirtName],
        ),
        (|to| to.boots_id = Some(643), &[PatchKey::BootsId]),
        (|to| to.gloves_id = None, &[PatchKey::GlovesId]),
        (|to| to.base_copy_id = Some(101334), &[]),
        (
            |to| {
                let look = to.appearance.as_mut().expect("his look");
                look.motion.free_kick = look.motion.free_kick.map(|stored| stored ^ 1);
            },
            &[PatchKey::Appearance(SettingKey::FreeKick)],
        ),
        (
            |to| {
                let look = to.appearance.as_mut().expect("his look");
                look.skin_color = None;
                look.hair.accessory = look.hair.accessory.map(|worn| !worn);
                to.boots_id = None;
            },
            &[
                PatchKey::BootsId,
                PatchKey::Appearance(SettingKey::SkinColor),
                PatchKey::Appearance(SettingKey::HairAccessory),
            ],
        ),
    ];
    for (at, (change, keys)) in cases.into_iter().enumerate() {
        let mut changed = entry.clone();
        change(&mut changed);
        assert_eq!(
            entry.differing_keys(&changed, PesVersion::Pes21),
            keys,
            "case {at}"
        );
        assert_eq!(
            changed.differing_keys(&entry, PesVersion::Pes21),
            keys,
            "case {at}, asked of the other"
        );
    }
}

/// PES 2015 alone draws the jaw depth, so it is compared there alone.
#[test]
fn differing_keys_leaves_the_jaw_depth_out_but_on_pes_2015() {
    let (_, entry) = fixture_player();
    let mut changed = entry.clone();
    let face = &mut changed.appearance.as_mut().expect("his look").face;
    face.pes15_jaw_depth = face.pes15_jaw_depth.map(|stored| stored ^ 1);
    assert_ne!(changed, entry, "the premise");
    for version in FIXTURES {
        let expected: &[PatchKey] = match version {
            PesVersion::Pes15 => &[PatchKey::Appearance(SettingKey::Pes15JawDepth)],
            PesVersion::Pes16
            | PesVersion::Pes17
            | PesVersion::Pes18
            | PesVersion::Pes19
            | PesVersion::Pes20
            | PesVersion::Pes21 => &[],
        };
        assert_eq!(
            entry.differing_keys(&changed, version),
            expected,
            "{version:?}"
        );
    }
}
