# Unlimited Tool Works: Aesthetics export plan: settings.toml

> **Plan:** work not built yet (the open phase's sections may be partly built). What the suite does now is described in `docs/spec/`.

Part of the [Aesthetics export plan](README.md). Section headings are unchanged from the single-file plan, so an existing pointer to a section still names it; only the file part of the pointer changed.

## Player settings in exports (settings.toml)

What exists of this is in `spec/aesthetics_export/settings_toml.md` "Player settings in exports (settings.toml)".

The save editor view can also **generate** these TOML files from an existing savefile, giving teams
a migration path from the current workflow. Generation (`PlayerSettings::from_player_skipping`,
shared with the Export upgrader) writes every key the save's version holds, so a generated file
reproduces the player as he is, whatever the defaults. A value past even its key's widest range
is the one exception, left out: the Save editor refuses the file that holds the key, and the
Export upgrader writes the rest of that file and reports the value.

It emits `boots_id`/`gloves_id` only for a stored ID from 1 to 100:

- 0 (the default boots, normal hands) stays unset, which is its default (the upgrader writes it
  in a Midcup output, where unset keeps the installed ID; the save editor, not knowing the
  export's coverage, cannot);
- an ID above 100 is custom content, which the upgrader migrates into a folder or link (the old
  per-team blocks start at 101 too) and the save editor leaves out.

It writes:

- `name` per the Export upgrader's rule (`true` when the folder's name part equals the save's
  name, the explicit string otherwise; the save editor, generating without a folder, writes the
  string);
- `shirt_name` as the save's string;
- no `height` or `weight`.

**Star rating and playing attitude are aesthetics.** Everything on a player that affects play
is a stat, carried by the Team TOML; everything else is an aesthetic, carried by the export.
The star rating affects how likely a player is to show up as the team's featured player in the
pre-match screen, and playing attitude only affects cutscenes, so both are aesthetics, in a
table named as the Save editor's group is:

```toml
[appearance.presentation]
star_rating = 0                 # 0 to 7 (PES 19 and later): how likely the player is to show up as the team's featured player in the pre-match screen. If he has fpc_on and none of his models shows the kit, the Compiler writes 0 instead; a minus sign (-7) keeps the number, only for special occasions
playing_attitude = 0            # 0 to 3 (PES 20 and later): only affects cutscenes
```

They counted as stats before only by default: they sit in the record's stats block, no key
carried them, and every split of a player's fields put what the export lacked on the stats
side, so the export could not set them and the Save editor left them outside the lock. Now:

- both default to 0, what the game gives a new player (most cup teams hold 0 or 7 stars on
  every player, and attitude 0); a version without the field ignores its key, as one before
  PES 20 ignores `dribbling`;
- generation writes both from the save, so an upgraded export keeps each player's values,
  and the aesthetics patch writes them as it writes the other `[appearance]` keys;
- the Team TOML carries them in its embedded `[appearance]` table, no longer beside the
  stats, and `diff` tags their rows aesthetics (`spec/pes_savefile/operations.md`
  "Save-to-save operations");
- an edit made in PES comes back to the export like the appearance keys' (below).

**From 0.1.0, a pre-match screen that shows the kit.** The pre-match screen's featured player
is where a member looks at a kit's colours while picking one. A player with FPC on shows none of the
kit there unless a model he wears, his own or a linked folder's, uses a texture that follows the
kit: a path holding a `kitN` token, or a `team_kit` stand-in (`spec/model_format.md` "Kit-dependent
assets"). A material that the game shows as the kit by itself counts too: one on a kit's shader on a
model of clothes (the same section), or one that the `.mtl` does not define
(`spec/team_compiler/messages.md` "XML/MTL content checks"). When none does, the
compiler writes his star rating as 0 whatever his `star_rating` key says, so a teammate whose
kit shows is more likely to stand there. A minus sign keeps the value for such a player:
`star_rating = -7` writes 7. The key's comment says so, and says the minus is only for special
occasions. A player with a `<id>.copy` link keeps his rating with no minus: he wears the face of a
player who can be the game's own or another export's, so the compiler cannot tell whether it shows
the kit. The minus is read in a `settings.toml` alone, and Generate settings.toml keeps it when
the save holds the same number.

**Edits made in PES come back to the export.** PES is the previewer for what only the game
shows well (the motions, played in context; the in-game face, built with its sliders), so
members keep tuning those in Edit mode, and Studio brings the result into the export's files
instead of the member copying it by hand. Without it an Edit-mode edit is lost: the next
compile's patch writes his motions and his look from his files, an absent key as its
default, over the edit.

- **Found from state, not from watching.** PES writes the save only when the member leaves
  Edit mode, and Studio may not have been running then, so nothing depends on seeing the write
  happen. Each compile that writes a save leaves a **compile record** beside its aesthetics
  patch in the output folder (`compile_record.toml`). For each save, it holds the look, the names
  and the boots and gloves IDs of every player that a compile wrote there, as the save has them
  after the write.

  - They are read back from the save, not copied from the patch, because the two can differ: on
    PES 2015 to 2017 a player given a base copy gets boots 61 in place of 0.
  - Compiles that write no save leave the record as it is. The save still holds what the last
    write gave it, so a newer record would show edits that nobody made.
  - Players whom a compile doesn't write keep what the record has of them, because teams can be
    compiled one at a time.

  Studio compares the save against the record:
  - at start, whatever tool is shown;
  - each time the Compiler checks its grid: when its view first opens, when the settings or the
    exports change, and when a run ends;
  - when the save or the record changes on disk;
  - before every compile.

  It never does so while one of its own compiles runs, because a compile writes the save first and
  the record after it, and between the two every player would look edited. Each time it opens the save itself, on a
  background thread. That takes well under a second, so the record keeps no fingerprint to tell
  whether the save changed.

  The players' folders are looked up by player ID in the exports as they are now. The record doesn't
  hold them, so folders and exports renamed since the compile are still found. Players whom no
  export holds any more, or whose export the next compile skips, aren't listed, since that compile
  doesn't write over them. Unticking an export in the compile column has it skipped too, so it takes
  the export's players off the table. Edits that the export holds too aren't listed either, since the
  compile would write the same value. Players for whom the save holds a value past even its key's widest range aren't
  compared, because the record's format takes none.

  When a key's value in the save differs from the record's, it was edited since. This holds for
  the motions, the appearance block's keys (the face sliders, skin, physique, strip) and the
  presentation keys on every compiled player: the save holds them all. The boots and gloves IDs are compared as generation
  writes them: a stock ID (0 to 100) that differs comes back as the key, and a custom one is folder
  content, which the table lists but can't bring. A player's names are compared only when the
  export carries `write_names`.
- **Into the export from one table.** When the comparison finds edits, a notice says "3 players
  changed in PES since the last compile". Its **Show**, and the blue **Bring in PES edits**
  button that stands beside Compile while there are any, open a table: under each player, a row
  for each changed setting, with a box, the export's value and the one in PES (the drafts'
  `bringEdits`). Settings and values read as the Save editor's Appearance screen shows them. That
  screen doesn't draw the face and the hair, so their values read as `ingame_face.toml` writes them.
  A new notice comes only when there is a change that the last one didn't cover, so bringing some of
  the changes gives none for the rest.

  **Bring into the exports** writes the ticked values through
  `PlayerSettings::from_player_skipping`'s conversion with `toml_edit`, keeping the files'
  comments: the motions and the appearance keys into `settings.toml`, the face, hair and iris
  keys into `ingame_face.toml`.

  Some changes can't be brought. They have no box, and the table says why:
  - the boots or gloves ID of a player whose models give him one, and any ID that isn't one of the
    game's stock models (0 to 100), since `settings.toml` takes no other;
  - a setting that the compile decides whatever the file says, because the next compile would write
    its own value again: the sleeves, the socks, the shirt tail and a custom skin of a player with an
    `fpc_on` or `fpc_off` marker, and a star rating that it writes as 0;
  - the face, hair and iris of a player whose folder has no `ingame_face.toml`. The game draws the
    in-game face only with that file, and adding it would change the head he wears, or make the
    next compile refuse his folder when it holds a face model;
  - a value past the range that the target version takes, which a save edited elsewhere can hold: the
    next compile would write the setting's default instead;
  - every change of a player whose `settings.toml` or `ingame_face.toml` has an error, until it is
    corrected;
  - every change of an export that is an archive, since Studio writes into none. The table says to
    unpack it.

  When no change in the table can be brought, its sentence says so, and Close is its only button. The
  blue button stands only while one of the changes could still be kept, with its box or by unpacking an
  archive, so that it never promises to bring in what can't be. Otherwise the notice alone tells of them.

  The boxes start ticked but for two kinds, so nothing is overwritten unasked:
  - a setting that changed in the export too since the compile, whose row says "changed in
    both". Its box is the choice between the two values;
  - the settings of a player whose folder `players.txt` gives to others too, since bringing one
    changes them all. When two of them have different values of one setting, ticking one unticks
    the other.

  Brought values aren't found again, because the export then holds what the save does. The record
  isn't touched: the next compile writes them there. The others stay in the table until a compile
  writes over them. A star rating that has a minus in the file keeps it when it is brought, or the
  next compile could write 0 again.
- **A compile asks first.** Compile opens the same table when it would write over an edit, with
  **Bring in and compile**, **Compile without them** and Cancel, and lists only the players that
  this compile writes.

  - It doesn't ask when nothing in the table could be kept: neither a box nor an archive to unpack.
    When only archives hold changes that could be kept, there is nothing to tick, so **Bring in and
    compile** isn't there.
  - A test output writes no save, so it doesn't ask. An autorun has nobody to ask, so it compiles,
    and the Warning below names the players.
  - When the save or the record changed a moment before the click, or a search still runs, the click
    waits for a new search, which takes under a second. What the last search found would miss the
    changes that a member made just before.
  - When a ticked change can't be written into its file, no compile starts, because it would write
    over the very change that the member chose to keep. The error names the file, as it does for
    **Bring into the exports**.
  - The question comes before Windows' own one about administrator rights, because the app that
    restarts with them compiles by itself, and nobody is asked then.
- **A compile never overwrites an edit silently.** When it writes another value over one that was
  edited since the last write, it reports the Warning `savefile_edits_overwritten`: one for the
  run, naming the players and the save's `.bak`, which still holds their edits until the next
  write. Edits that the export holds too are not lost, so they aren't reported. The Warning
  names at most ten players and counts the rest, because putting another save in the same place
  makes every player look edited.
- **Into the save only when PES is closed.** PES can write its own save from its memory when the
  member leaves Edit mode, so a write Studio makes to that save
  while Edit mode is open can be lost then (`save_editor/editing_ui.md` "Writing a save while its game runs").
  A compile's
  pending patch (`savefile_skipped_pes_running`) waits until the running-PES probe sees the
  game closed; the shell then offers **Apply to the save** (at once, when Studio starts with
  PES not running).

What Edit mode writes was measured on PES 2021 (2026-12-24), on a save with a patch applied, by
comparing the save before and after:

- **Each change is in the save**: two motions, a neck length, the sleeves, the jawline and the hair
  colour. Only one other key moved: `pes15_jaw_depth`, which PES 2021 moves with the jawline and
  only PES 2015 draws. On the other versions the comparison leaves it out.
- **The record's `Edited*` flags say nothing about an edit.** The game set some on a player who
  was only opened, and on one whose values were changed and put back, so they are never compared.
- **Face and Hairstyle are greyed out** for a player who has a face model, so his in-game face
  can't be edited there.

The record-to-keys conversion is `pes_savefile`'s `PlayerSettings::from_player_skipping`, a lib both
tools already reach, never a copy in a tool crate: the Compiler finds and brings the
edits, and one tool crate never depends on another.

The in-game hair ranges of PES 16 to 20, which no game measured, are assumed from PES 21's. The
spec's rule for an unmeasured range applies to them too: the range is its field's bits, for
generation and the compiler's narrowing alike, as built for the face types
(`spec/pes_savefile/operations.md` "Cross-version player conversion").

They have no per-version table yet, every version sharing PES 21's measured range, and no real
save holds a hair value past it (the fixture saves' round trip,
`every_fixture_player_round_trips_through_his_settings`), so the table is built when such a
value is found.

---
