# Unlimited Tool Works: Save editor plan: Aesthetics

> **Plan:** work not built yet (the open phase's sections may be partly built). What the suite does now is described in `docs/spec/`.

## Full Player Customization (FPC)

FPC is the 4cc system for fielding **FBMs (Full Body Models)**, custom models that replace
the player's entire body; the system and its presets are specified with `libs/fpc`
([spec](../../spec/libs/fpc.md)).

The editor's side of this, ported from `fpc.cpp`, is a per-player toggle and a team-wide
on/off that apply `libs/fpc`'s FPC enable/disable presets (their fields are listed in the
[libs/fpc spec](../../spec/libs/fpc.md)). The strip settings that break or bend hiding (inners,
undershorts, taping, the gloves checkbox) are reported by its interference rules in the
Appearance section, not cleared. The same presets serve the
[Compiler's](../team_compiler/README.md) per-player-folder `fpc_on`/`fpc_off` marker
files, so the editor's toggle and the compiler's markers cannot drift apart.

- **The hide IDs are a common setting.** Any boots or gloves ID the game has no model for
  hides the body; 55 and 11 are the 4cc convention, not a game fact. So the two IDs are
  common settings (`fpc_hide_boots_id`, `fpc_hide_gloves_id`, defaults 55 and 11; core plan
  "Settings menu"), and `libs/fpc`'s hide preset takes them as an `fpc::HideIds` value rather
  than reading constants.

  The editor's Hide default body, Show default body, Ctrl+I, the Team menu's two entries
  and the classifier (`is_fpc_player`) read the setting, and so do the
  compiler's `fpc_on` marker and its default-ID rule. One setting, not one per tool: a
  compiler writing 60 for a marker and an editor reading only 55 as hidden would show every
  compiled FPC player as "The default body is currently shown".

  A hide ID is valid in the stock band only, boots 1 to 100 and gloves 11 to 100: above 100
  the compiler allocates its per-team blocks (an ID there would be another player's real
  model), and gloves 1 to 10 are the goalkeepers' real gloves. Whether an ID in the band
  exists in a given game is the member's knowledge, as it is for 55 today.

  Changing the setting does not rewrite a save: a player hidden with the old ID reads "The
  default body is currently shown" afterwards, and Show default body leaves his ID alone (it is
  no longer the hide ID); the help says so.

- **A model's own IDs are kept.** The wiki's hide list reads "Boots 55 (or any other
  nonexistent boots ID), or your FBM's custom boots if it uses that", and the compiler keeps a
  `settings.toml`'s own `boots_id` over the marker's (TC-BIN-29). So the editor writes a
  preset's boots or gloves ID only where the record holds 0 or the hide preset's ID, and keeps
  any other: hiding turns 0 into 55 and keeps 627, showing turns 55 into 0 and keeps 627
  (55 standing for the configured hide ID, above).

  4ccEditor's `enable_fpc_invis_for_player` and `disable_fpc_invis_for_player` do the same.
  On PES 15 to 17 they also set the Custom skin when hiding. Hide default body does not,
  since the wiki's full hide sets no skin and the Custom skin is its partial hide's setting
  (both tools' Show default body give such a player the Light skin back, so the two
  converge).
- **Hide and Show, not a checkbox.** A player hidden by his model's own boots ID reads as not
  hidden to `is_fpc_player`, which sees only the save (the hide ID or a custom skin),
  so a checkbox drawn from it would stay unticked after a click and could never show him
  again. The Appearance section draws the classifier's reading ("The default body is currently
  hidden" or "The default body is currently shown") with two actions, Hide default body and
  Show default body. Ctrl+I shows a player the classifier reads as hidden and hides any other,
  and the Team menu's `Hide default body (Enable FPC)` and `Show default body (Disable FPC)`
  are the same two actions over the team. The Player menu has one entry, on Ctrl+I, whose
  label is the one of those two it will do, by the classifier's reading of the selected
  player: `Toggle FPC settings` did not say which way it would go. The brackets name the
  cup's word for it beside the plain one, since a member looks for either.
- **The findings are catalog codes.** `fpc::check`'s codes are rows of the tool's message
  catalog (`fpc_inners_break_hiding`, `fpc_undershorts_break_hiding`, `fpc_taping_shows_pieces`,
  `fpc_gloves_checkbox_winter_gloves`), so the section's text and the help's Messages topic
  are one; they join the spec's Messages table when this phase closes. The fifth,
  `fpc_custom_skin_on_non_fpc`, is no row: the save's classifier counts a custom skin as
  hidden, so the editor never meets it, and only the compiler, which classifies by the
  folder's marker, can.

---

## Read-only aesthetics

A player's aesthetics are owned by the team's export: `settings.toml`, `ingame_face.toml` and
the models decide them. On every engine the Compiler resolves them into an **aesthetics
patch** (format in "Aesthetics patch" of the [Savefile plan](../pes_savefile/operations.md)),
and the save editor applies the patch. Hand-editing the same fields here would create the
two-sources problem: the next patch silently overwrites the hand edit, or the hand edit
silently diverges from the DLC.

That holds for a cup whose looks this suite's Compiler builds. A cup whose save is the
looks' home (DBC7: PES 17, compiled with the old tooling) edits them in the save as 4ccEditor
did. So the lock is a setting of the Save editor's section, **"Aesthetics from exports"**
(`aesthetics_from_exports`), **off by default**. Off, every aesthetics path below edits as
4ccEditor's did, with no ownership line and no switch drawn. On, the editor **does not edit
aesthetics** but through the switch:

- The Appearance screen renders its values disabled, with one
  line of explanation ("The team's export owns the aesthetics, so edit its `settings.toml`
  (or its `ingame_face.toml`, for the face, hair and iris), recompile, then apply the patch", and
  a link to the apply action).
- The same lock covers every other aesthetics write path: the team operations that write
  appearance fields (set boots/gloves IDs for everyone, hide/show the team's default body, clear visual
  flags, the FPC toggle), Fix database (it clears the same flags), the aesthetics section of
  Team TOML and legacy squad imports (the section checkbox is disabled, gameplay and tactics
  import as before).

  Copy/swap stats needs no lock: it never moves a look, the free-kick motion included. A
  roster drag is not a look's edit: it moves a whole player to another slot, his looks with
  him, and the next patch writes each id's looks from its export.
- **Apply aesthetics patch** is the one aesthetics write open by default:
  1. open a patch;
  2. the version must match the save and the allocation scheme the suite's (refused
     otherwise, save untouched);
  3. the comparator's preview lists every player the patch will change with old → new;
  4. applied through the undo pipeline;
  5. saved only when the user saves.

  A team the save lacks is reported and skipped; the rest applies.

  The panel (the Savefile menu's entry, and the ownership line's link) holds `Open patch…` and
  `Apply` on its first row, then the file's name with what the patch writes: one team by its
  players' places (`team 739 /o/, players 01, 09`), several by their counts (`52 teams, 1183
  players`), since a whole cup's compile names every player of some fifty teams. A refusal is
  the CLI's sentence (`<path>: the patch is for PES 2021, the save is PES 2017`) in the error
  colour; each skipped team or player is a warning line (`Team 714 /co/ is not in this save:
  its players are skipped.`). These lines scroll with the preview, in one area under the
  summary, so that both buttons stay in view however long the patch is.

  The preview is the open save as it stands against the patch applied to a copy of it, laid
  out as the unsaved-changes table: the columns Item, Old value and New value, the item the
  player's display name and the field's label in the views' terms (`TAKUMI · Free kick`), the
  values in monospace, the item's click selecting the player (its tooltip `Click to switch to
  this player`).

  The preview is recomputed when the save changes (an edit once it has settled, an undo,
  another save opened), not frozen at Open. A drag or a text edit in flight keeps the last
  preview drawn, since recomputing it every frame would slow the edit, and Apply recomputes a
  preview so held before it writes, never a list an edit since made stale. Opening the panel
  reads its file again, so a patch that another compile has since written anew is the one
  listed and applied. A panel left open keeps the list it shows, which is what Apply writes.
  So after Apply the list is empty and `Applied. The changes stay unsaved until you click Save.`
  stands in its place until the next change or Save, which make it untrue. A patch whose values the save already holds lists nothing and says so, and
  Apply is disabled whenever the list is empty. An undo of the Apply brings the list back.

  Patches apply cleanly in sequence: a midcup patch carries only the teams it recompiled and
  only the fields their compile resolved.
- **Unlock: "Edit aesthetics anyway"**, a switch in the Appearance section, drawn only while the
  setting is on, off at every start of the tool. Turning it on re-enables all the paths above
  for the session, with the note that a later patch might overwrite whatever is edited by hand. The
  note stands at the switch's right, so that nothing under them moves when it shows.

  It exists for the cases the rule does not cover (a team with no export, a cup-night fix when
  recompiling is not an option), and it is a session switch rather than a second setting so
  that a machine set to "Aesthetics from exports" cannot quietly stay unlocked.

  The setting is off by default because the cup the suite serves first (DBC7) keeps its looks
  in the save. Its row in the settings menu carries the tooltip "On when the cup's looks are
  compiled from exports: the save's aesthetics are then read-only, behind Edit aesthetics
  anyway on the Appearance screen."

Gameplay data (stats, skills, positions), team data and tactics are unaffected: they were never
the compiler's, and the savefile builder edits them as before.

---

## Aesthetics transplant

Built after Release 0.1.0 (0.2.0 or later); 0.0.1 and 0.1.0 ship without it.

A team's looks copied from a save into the team's export, the files the Compiler compiles
from, never into a save: aesthetics live in the exports, and a look written into a save is one the
next compile overwrites.

Midcupping's save-to-save transplant is not kept, in the window or on the command line. Its one
remaining use, a team with no export, is served by generating the export from the save
(`interchange.md` "Interchange formats in the UI", `settings.toml` generation) and editing it there.

- Pick a donor save, then one of its teams by name (a combo that also takes typing).
- The team's roster as checkboxes, one per filled slot, `NN name` (the slot, 01-23, and the
  display name): the roster slot is what identifies a player, as it names his folder in the
  export (its folder name's number, or a root `players.txt`); shirt numbers are free text and
  identify nobody.
- The target is that team's own export in the exports folder, found the way the Compiler
  finds a team's export; each checked slot's player folder in it. Cross-team copies are out of
  scope (a member copies the TOML files by hand). A missing export or a checked slot with no
  folder refuses the whole run before anything is written, naming what is missing.
- Each target folder's `settings.toml` and `ingame_face.toml` are updated in place through
  `toml_edit` (only the keys the donor's look carries are written; comments and every other key
  stay); the keys and values are the ones Generate settings.toml and Generate in-game face
  write for the same player. A missing `settings.toml`, and an `ingame_face.toml` that is only
  the empty marker, are written whole as Generate writes them, comments included. A missing
  `ingame_face.toml` is not created, since the file marks the folder as wearing the in-game
  face, which the save cannot say: a face-model player's folder would lose its face. A donor
  value past its key's range refuses the update of the file holding that key, shown in the
  preview, as Generate refuses its file; a file holding no such value is still updated.
- **Preview before writing**: every file listed with the keys it changes, old → new, so a wrong
  team or slot is visible before it does damage.
- Not under "Read-only aesthetics": writing the export is where a look is meant to change.
