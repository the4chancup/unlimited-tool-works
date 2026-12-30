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

**Edits made in PES come back to the export.** A compile already warns when it writes over an edit
made in Edit mode, which it finds by the compile record it keeps in the output folder (the same title
in `spec/aesthetics_export/settings_toml.md`). What is still to come is Studio bringing such edits
into the export's files, so that the member needn't copy them by hand.

- **Found without a compile.** Studio compares the save against the record:
  - at start, whatever tool is shown;
  - each time the Compiler checks its grid: when its view first opens, when the settings or the
    exports change, and when a run ends;
  - when the save or the record changes on disk;
  - before every compile.

  It never does so while one of its own compiles runs, because a compile writes the save first and
  the record after it, and between the two every player would look edited. Each time it opens the save itself, on a
  background thread. That takes well under a second, so the record keeps no fingerprint to tell
  whether the save changed. It then reads the exports of the teams with a changed player. That takes about as
  little for folders and `.zip` files, but one to three seconds for each `.7z`, which has to be unpacked whole.

  The players' folders are looked up by player ID in the exports as they are now. The record doesn't
  hold them, so folders and exports renamed since the compile are still found. Players whom no
  export holds any more, or whose export the next compile skips, aren't listed, since that compile
  doesn't write over them. Unticking an export in the compile column has it skipped too, so it takes
  the export's players off the table. Edits that the export holds too aren't listed either, since the
  compile would write the same value. Players for whom the save holds a value past even its key's widest range aren't
  compared, because the record's format takes none.

  Every key of the look is compared, and the boots and gloves IDs as generation
  writes them: a stock ID (0 to 100) that differs comes back as the key, and a custom one is folder
  content, which the table lists but can't bring. Players of `Midcup` exports whose folders give no
  ID keep the one in the save, so a change of theirs isn't listed. A player's names are compared
  only when the export carries `write_names`.
- **Into the export from one table.** When the comparison finds edits, a notice says "3 players
  changed in PES since the last compile". Its **Show**, and the blue **Bring in PES edits** button
  beside Compile, open a table: under each player, a row
  for each changed setting, with a box, the export's value and the one in PES (the drafts'
  `bringEdits`). Settings and values read as the Save editor's Appearance screen shows them. That
  screen doesn't draw the face and the hair, so their values read as `ingame_face.toml` writes them.
  The sentence over the table says that the next compile will write over the changes, as the one of
  Compile's question does.
  A new notice comes only when there is a change that the last one didn't cover, so bringing some of
  the changes gives none for the rest.

  **Bring into the exports** writes the ticked values with the writer that the Save editor's
  Generate uses (`PlayerSettings::update_toml`), keeping the files' comments: the motions and the
  appearance keys into `settings.toml`, the face, hair and iris keys into `ingame_face.toml`. Only
  ticked values are given to it, so a boots or gloves ID of 0, which generation leaves out, is
  written as 0.

  The click first searches again, as a click on Compile does (below). When that finds other changes than
  those listed, nothing is written, and the table shows the new ones. It says that its list has just
  changed, because the new one can look the same at its top. When there are none, it closes, and a
  notice says that the list has just changed, so nothing was done. The
  window learns of a changed export only once its check of the exports has ended, which can take
  minutes, so what is listed can be out of date for as long.

  An open table whose list changes with no click stays open too, on the new list, and says that it has just
  changed. We don't close it, because a quick compile may be waiting for that (below). Only when nothing is
  left to list does it close, and that compile then starts, as when the member closes it.

  Names are shown without their colour codes. When only those differ, the value in PES reads "Snuffy
  (other colors)".

  Some changes can't be brought. They have no box, and the table says why:
  - the boots or gloves ID of a player whose models give him one, and any ID that isn't one of the
    game's stock models (0 to 100), since `settings.toml` takes no other;
  - a setting that the compile decides whatever the file says, because the next compile would write
    its own value again: the sleeves, the socks, the shirt tail and a custom skin of a player with an
    `fpc_on` or `fpc_off` marker, and the star rating of an `fpc_on` player whom the last compile
    gave a 0, unless he has a `.copy` link or the file keeps the rating with a minus. That 0 may
    have come from the file and not from his models, but only the next compile reads the models, so
    the table offers no box;
  - the face, hair and iris of a player whose folder has no `ingame_face.toml`. The game draws the
    in-game face only with that file, and adding it would change the head he wears, or make the
    next compile refuse his folder when it holds a face model;
  - a value past the range that the target version takes, which a save edited elsewhere can hold: the
    next compile would write the setting's default instead;
  - every change of a player whose `settings.toml` or `ingame_face.toml` has an error, until it is
    corrected;
  - every other change of an export that is an archive, since Studio writes into none. The table says to
    unpack it, but only for a player with a change that would then have a box.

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
    and the Warning `savefile_edits_overwritten` names the players. One that `quick_compile.bat`
    asked for, or that a window restarted as administrator goes on with, doesn't start while the
    table is open, though: it waits until the member has brought the changes or closed the table, or
    it would write over the changes that they are reading about. The table says that it waits, since
    closing it starts that compile. One that the Compile button would refuse doesn't wait, and is
    dropped. When Bring into the exports can't write a file, or the changes to bring are gone from the
    list, the waiting compile is dropped too, for the same reasons as below.
  - Each click waits for a search of its own. The last one found what
    the save and the exports held then, and a member may have changed either since. While it waits,
    Compile is greyed, its tooltip saying what it waits for, and so are the buttons of the table and of the question that
    bring changes in or compile. A second click would start the search again. A click also takes
    the place of the compile that `quick_compile.bat` asked for, while that one still waits for the
    first check: it would start over the open question.
  - The question's two buttons that compile search again too. When they find other changes than those
    listed, the question is asked again over the new ones and says that the list has just changed.
    When none of the new ones could be kept, **Compile without them** compiles at once, while after **Bring in and
    compile** the question closes, nothing is compiled, and a notice says that the list has just changed. A list is
    also empty when the save or a player's file couldn't be read, so an empty one doesn't show that the
    changes to bring are safe.
  - What a search finds with no click leaves the open question as it is, since each answer searches again.
  - When a ticked change can't be written into its file, no compile starts, because it would write
    over the very change that the member chose to keep. The error names the file, as it does for
    **Bring into the exports**.
  - The question comes before Windows' own one about administrator rights, because the app that
    restarts with them compiles by itself, and nobody is asked then.
  - The game may write the save again during the compile, when the member leaves Edit mode to have the save
    updated. The question about the save says how to keep what they changed there
    (`plans/team_compiler/gui.md` "A save the compile did not update is one click away").
- **Into the save only when PES is closed.** PES can write its own save from its memory when the
  member leaves Edit mode, so a write Studio makes to that save
  while Edit mode is open can be lost then (`save_editor/editing_ui.md` "Writing a save while its game runs").
  A compile's
  pending patch (`savefile_skipped_pes_running`) waits until the running-PES probe sees the
  game closed; the shell then offers **Apply to the save** (at once, when Studio starts with
  PES not running). A patch applied this way updates the compile record as a compile does.
  Otherwise its values would look like edits made in PES.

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
