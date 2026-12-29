# Changelog

## [Unreleased]

### Important

- **Save editor**: PES 2019 and PES 2021 are now officially supported, as PES 2017 was: what
  the editor writes into their saves has been checked in each game. While a save of another
  version is open, the status bar now says that it is not officially supported.
- **Export upgrader and Compiler**: the legacy mode that kept an old export's boots and gloves
  IDs is gone, with the upgrader's `--legacy-ids` option, which `quick_upgrade.bat` no longer
  passes. The Compiler no longer reads the `legacy_ids.toml` files that mode wrote into
  upgraded exports: it warns about them as about any unknown file, and gives the exports' boots
  and gloves IDs of its own. Delete those files from your exports.
- **Compiler, Save editor and Export upgrader**: some settings now take a name
  (`spectacles = "oval_half_frame"`), no longer a number, so you can read the files without
  looking the numbers up. In `settings.toml` they are `skin_color`, the two wrist tape colors,
  `spectacles`, `spectacles_color` and `gloves_color`. In `ingame_face.toml` they are
  `iris_color`, `eyebrow_style` and the hair's `accessory_color` and `pes15_type`.
  Files that still hold a number for one of them are refused. To update a file, replace the
  number with the name that the file's own comment gives it, in quotes and with `_` for each
  space: `2 rectangle half frame` becomes `"rectangle_half_frame"`. Leave out notes in brackets
  and everything from a `;` on: `0 none (skinhead, special)` becomes `"none"`, and
  `4 dreadlocks; PES 15 only` becomes `"dreadlocks"`.
- **Compiler and Save editor**: `aesthetics_patch.toml` files that the Compiler wrote before
  this release are refused, because they hold those numbers too. Compile the export again for a
  new one.
- **Save editor**: Team TOML files now write those settings by name too. Files with numbers
  still import.
- **Save editor and Ruleset editor**: /vt/ League 10 is no longer a built-in ruleset or a
  template. If you had it picked, the Save editor falls back to 4cc Autumn 26 with a notice:
  pick your cup's ruleset again in the dropdown.

### Useful

- **Save editor and Ruleset editor**: added the /vt/ League 12 Friendlies and Tag Team Cup 7
  rulesets, in the Save editor's ruleset dropdown and as Ruleset editor templates.
- **Ruleset editor**: ruleset summaries now say that each A position past those a player is
  given costs a card, and whether the ruleset has custom checks, which the summary leaves out.
- **Save editor and Ruleset editor**: the color picker's hex field now also accepts `0xRRGGBB`,
  as Kit Manager writes colors.
- **Save editor**: Team TOML files now write the automatic substitution setting by name
  (`substitution = "very_late"`), no longer as the number the save stores. Files that still
  hold a number import as before.
- **Save editor**: importing a Team TOML file or a Texport now also brings the team's rivals,
  the texts on its supporters' banners and two of the game's tactics settings: Switch Preset
  Tactics (PES 2019 and later), which lets a team use all three presets in a match, and Auto
  Lineup Select (PES 2017 and later), which lets the game pick the lineup. Imported teams were
  left with those of the teams they replaced. Copied Gameplans now carry the two settings too.
- **Save editor**: after a click on a player of the Gameplan pitch, the arrow keys now move him
  one step at a time.
- **Save editor**: team colors now show as their red, green and blue from 0 to 63 (`10 20 30`),
  the numbers the game's Team Colour screen shows, no longer as a hex color. The color picker's
  R, G and B fields now show and take the same numbers for team colors.
- **Compiler**: player folders, portraits and kit folders can now be numbered with a space
  instead of a hyphen: `15 Snuffy`, `05 Bob.png`, `p1 Lakers`.
- **Compiler**: you can now supply the smaller copies of a texture that the game draws from
  farther away, as images beside it (`body_mip2.png`). You can also fade the copies the
  Compiler makes, with a list of values in the texture's name
  (`body_mips_alpha255-255-127-0.png`), so that a model shows or hides depending on the
  camera's distance.
- **Compiler**: players can now wear another player's face. Put an empty file named after the
  other player's ID (`7511.copy`) in the folder of the one who wears it.
- **Export upgrader**: players who wear another player's face in the save now keep it: the
  upgrade puts that file in their folders. Those with a face of their own in the export keep
  their own, and a warning says so.
- **Save editor**: typing the start of a nation's name in the open Nation list now picks it, as
  typing its ID does, and Escape in the open list now puts back the nation it opened on.
- **Save editor**: under DBC7, each team's formation picture and its medals on the Gameplan
  pitch now take about a tenth of a second, where they took about two.
- **All tools**: UTW now keeps a record of the five times it was opened before the current one,
  with the saves opened and written each time. Report a problem's new box
  `Include earlier sessions` adds that record to the file, for problems that began before UTW
  was last opened, such as a crash.
- **Save editor**: added the **Squad** screen, beside **Gameplan**, which shows a whole team in
  one table you can edit like a spreadsheet.
- **Save editor**: several players can now be selected and their stats edited together. The
  **Select all similar players** button, under the player list, opens a window that selects the
  players like the selected one (a tier's, say), and Ctrl+click adds a row to the selection or
  takes it out.
- **Save editor**: saving the game's own save (`EDIT00000000`, `EDIT.bin` on PES 2015, in its
  folder under `Documents\KONAMI`) while its PES runs now offers Reload and Save, which reads
  the save again and writes your unsaved changes onto it, so what you changed in the game's
  Edit mode is kept. Where both changed one value, the Save editor's wins. Leave Edit mode
  before you click it. Any other file is saved at once.
- **Save editor**: Save no longer brings back the players' old looks when a compile wrote new
  ones into the save you have open. It reads the file again and adds your changes.
- **Save editor**: Fix database now runs at once, with no question first, and the status bar
  says what it repaired. Ctrl+Z undoes it. On PES 2015 to 2018 it no longer removes a face
  copied from another player.
- **Save editor**: Save a picture of the formations now shows, before you save, that its file
  name is already in the folder: the name's box turns amber and its tooltip says so. Save then
  replaces the file with no question.
- **Save editor**: importing a rules file whose name or description an earlier import has now
  replaces that import with no question, and the status bar names what it replaced.
- **Save editor**: the Comparator's second save is now picked from a list of the game's own
  save and your recent saves of the same PES version, in place of the Pick… button. Browse… at
  the list's end opens any other file.
- **Save editor**: portraits compiled or copied into your PES folder while UTW is open now show
  on the Gameplan pitch once you come back to the editor, no longer only after a restart.
- **All tools**: the first start now also asks which PES version you play. It suggests the one
  whose save changed last, or else the newest PES found in its default folder.
- **Save editor**: importing a team file with a shirt number too high for the save (999 on PES
  2017, which stops at 255) now writes the highest number and says so. The whole file was
  refused before.
- **Save editor**: `check-aatf` now gives the shirt number and name of the player each problem
  is about, no longer only his ID.
- **Compiler**: messages about names that don't exist, such as a link to a missing file, now
  give the nearest name that does, and messages about something left out now end with what it
  was (`folder left out`). When a player's face, boots or gloves are left out, the message now
  says which.
- **Compiler**: teams' kits and collars can now use collar 77, which 0.0.2 kept for the
  referees' marker.
- **Compiler**: from PES 2019 on, players with `fpc_on` none of whose models show the team's
  kit now get a star rating of 0, so the pre-match screen is more likely to feature a teammate
  whose kit shows. To keep a player's rating, write it with a minus in his `settings.toml`
  (`star_rating = -7`). Players with a `.copy` link keep theirs too.

### New checks

- **Compiler**: two checks are new for team exports: `Full` exports with no logo at their root
  get the error `logo_missing`, and on PES 2017 to 2021 players with no portrait get the
  warning `portrait_missing`. In `Midcup` exports they are reported only when the CPKs
  installed before the one being compiled hold no portrait for them either.
- **Export upgrader**: exports upgraded as `Full` with no logo now get the error
  `logo_missing`, and nothing is written. On PES 2017 to 2021, players with no portrait in an
  export upgraded as `Full` now get the warning `portrait_missing`, and the export is still
  written.
- **Save editor and Compiler**: saves in which two teams have the same Manager ID, or a team's
  Manager ID belongs to no manager, are no longer written. PES 2019 does not load such saves.
- **Compiler**: `check` now also reports what only a compile told you: textures that PES 2018
  to 2021 models use and nobody supplies, texture sets with no file for one of the export's
  kits, linked folders with different textures of one name, two teams replacing one collar,
  kits with no colors for the game's menus, logos that will be enlarged, and installed kits the
  compile cannot change.
- **Compiler**: two warnings are new: `kits_folder_missing`, for `Full` exports with no kits,
  and `model_name_type_misplaced`, for boots or glove models that PES 2018 to 2021 would show
  as hair because of their name, such as `boots2.fmdl`.
- **Save editor**: the VGL 26 and VGL 27 rulesets now also report teams that have Auto Lineup
  Select on. It is one of the support settings, which the league's rules want off, all but
  Switch Preset Tactics.

### Fixes

- **Save editor**: PES 2019 refused to import the Texports the editor wrote, because the
  checksum the game checks in each file wasn't being written. Texports now carry it.
- **Save editor**: importing a team from a Team TOML file now sets the team's name flag when
  the import renames the team, as renaming it in the game does. The game shows a team's own
  name only with that flag set, so imported teams could show their league slot's label instead.
  Teams imported with 0.0.2 keep the flag clear when the same file is imported again: rename
  them once in the game.
- **Save editor**: PES 2019 shows a player's own name only when the save marks him as edited,
  and PLACEHOLDER otherwise. Importing a Team TOML file that changes a player's name or shirt
  name now marks him, as renaming him in the game does, and so does a Make button that colors
  his name. Copy/swap stats now leaves each player's mark as it was, so copying stats from an
  unmarked player no longer hides the target's name.
- **Save editor**: the list of a whole cup's aesthetics patch, and the list of unsaved changes
  once you apply it, could freeze the window for several seconds. They now open faster.
- **Compiler**: referees with no face model, whose body model brings their head, showed the
  game's own referee head floating over it. They now get an empty face, as team players in the
  same case do.
- **Compiler**: in multi-CPK mode, compiling a side event into `teams2` wrote the bins CPK with
  that event's team colors and kit configs alone, so the main cup's left the game. Multi-CPK
  compiles now build on the bins CPK installed in the game, and the teams they don't compile
  keep theirs.
- **Compiler**: compiles that deploy stopped with `dpfilelist_outdated` when `DpFileList.bin`
  didn't list the referees CPK, even with the referees export disabled by a `NO_USE` file. That
  export is now left out entirely while it is disabled.
- **Compiler**: the DpFileList upgrade left some CPKs of older DLCs out of the game: midcups
  with files in them, because empty ones held the official names, and the CPKs that older DLCs
  call `base`, `base2` and `stockkit`. They now all get an official name, taken from an empty
  CPK if need be.
- **Compiler**: on PES 2018 to 2021, faces, boots and gloves made of several `.model` files
  were left out with `skl_merge_conflict` in most exports holding any, because the converted
  files disagreed by rounding errors or by a bone one file left without its parent. Such parts
  now merge into one model.
- **Compiler**: on PES 2018 to 2021, `glove_l.model` and `glove_r.model` files that also hold
  the player's arms or knees showed the arms stretched far outside his body and hid the knees,
  because gloves there move with the hand and forearm bones alone. The arms and knees now go
  with his face.
- **Compiler**: on PES 2018 to 2021, players' own `face.xml` files are no longer ignored when
  their folders hold `.model` files. These files say which `.mtl` each model takes and which
  models come from `Common/`. Without them, many players of exports made for PES 2015 to 2017
  were left out, or lost their body, hands or kit. Models that the file doesn't list, or lists
  only for players seen from afar, are now left out, as those games do.
- **Compiler**: players are no longer left out because a `.mtl` lacks one of their models'
  materials. They now get a warning, and the game shows the team's kit there, or plain white.
  Models with no `.mtl` at all still leave their player out, now with the error
  `model_mtl_not_found`.
- **Compiler**: on PES 2018 to 2021, players no longer lose their face or gloves when the
  `.mtl` files of two of their models give one material name different settings.
- **Compiler**: players whose `.common` link or `face.xml` names a model of `Common/` that
  changes with the kit (`pants_kitN`) are no longer left out. PES 2018 to 2021 can't change
  models with the kit, so there they wear the same one with every kit, and a warning says so.
  On PES 2015 to 2017 only the `face.xml` brings the model in: a link to one still gives none.
- **Compiler**: on PES 2018 to 2021, players are no longer left out because a mesh of their
  `.model` has more than 21,845 faces. Such meshes are now split.
- **Compiler**: on PES 2018 to 2021, hair and other parts cut out by their texture's
  transparency no longer show the empty parts of the picture, such as long white strips.
- **Compiler**: on PES 2018 to 2021, hair, hats and other models that `face.xml` types as
  `head` no longer lie on the ground between the player's feet.
- **Compiler**: on PES 2018 to 2021, clothes and hands made as `.model` files that leave their
  picture to PES 2017 are no longer gray. Clothes now show the team's kit, and hands the game's
  light skin. Clothes that name a picture which PES 2017 covers with the kit now show the kit
  too.
- **Compiler and Export upgrader**: `.dds` textures whose smallest copies are a few bytes
  short, as some programs write them, are no longer refused.
- **Compiler**: on PES 2015 to 2017, players lost their hair when their `face.xml` didn't list
  it, and had it stretched down to their ankles when their folder held no `face.xml`. The game
  loads `hair_high_win32.model`, `hair_d_win32.model` and `hair.mtl` by name, so they are now
  always packed under those names.
- **Compiler**: on PES 2015 to 2017, textures of `Common/` that a `.mtl` named by another
  extension than `.dds` (`team_common_folder/kit_shirt.png`) did not show in the game. They now
  do.
- **Compiler**: on PES 2018 to 2021, a texture named `pants_kitN` beside `pants_kit1` stopped
  the whole compile. It now serves the kits that have no texture of their own.
- **Save editor**: saves holding no cup team (IDs 701 to 920), such as one made from the stock
  game, opened to an empty list with no reason given. The editor now shows a warning saying so,
  and the command line's `check-aatf`, `export-toml --all-teams` and `export-teams-list` refuse
  them. In the Savefile menu, `Output rosters to TSV…`,
  `Save formation pictures for a range of teams…` and `Multi-team AATF…` are now gray on such
  saves, with the reason in their tooltips.
- **Save editor**: in a window larger than the default, the screens spread their columns and
  stretched their panels across it. They now keep their default layout, centered, while the
  player list shows more rows and the Live AATF panel takes the whole width.
- **Ruleset editor**: in a window larger than the default, the toolbar, the bottom bar and the
  form stretched across it. They now keep their default width, centered. The preview now stands
  at the window's right edge and can no longer be resized.
- **All tools**: when the PES folder setting holds a file's path, such as the game's exe, the
  tooltip of the sidebar's PES version box now says that it is not a folder, no longer that the
  folder is missing.
- **Save editor**: on the Gameplan screen, the goalkeeper is no longer offered as Counter
  Target's target. PES 2019's own picker never offers him and shows a keeper target as OFF.
  Keepers already set as the target now show as Unassigned.
- **Compiler and Export upgrader**: damaged `.ftex` textures whose size does not match the data
  they hold now give an error that names them, where they could close the program or write a
  cut or padded texture. The Export upgrader reads only the kits' textures, so for any other
  the error comes when you compile.
- **Compiler and Export upgrader**: damaged `.fmdl` models with a face count far larger than
  their file holds no longer close the program. The Export upgrader keeps such models, and the
  Compiler gives an error on them.
- **Compiler**: on PES 2018 to 2021, the referees' marker on the grass never showed in a match,
  because it was written under a name the game doesn't load for referees. It now shows, with
  the picture of the export's own `ref_marker.dds`.
- **Ruleset editor**: on the start page, the reason a rules file could not be opened now shows
  at once, where it could stay out of sight until you scrolled down.
- **Export upgrader**: referee exports are no longer refused because some of their folders are
  not in their referee list. Those folders are left out with a warning.
- **Export upgrader**: zips with a folder whose name Windows can't hold, such as one that ends
  in `?` or in a space, are no longer refused. Such names are now cleaned.
- **Export upgrader**: exports whose gloves folder also holds other models, such as skates, are
  no longer refused. The game doesn't draw those models, so they are left out with a warning.
- **Save editor**: with a save open, moving a CPK into PES's `download` folder over one of the
  same name no longer fails with Windows saying that the file is open in another program.
- **Save editor**: the **Apply aesthetics patch** panel now reads its patch again each time you
  open it. If you had compiled again since picking the patch, it still listed and applied the
  old one.
- **All tools**: on a PC where OneDrive holds the Documents folder, UTW now also finds the PES
  saves in the PC's own Documents folder. It looked only in OneDrive's. Where both hold a save,
  it takes the one changed last.

### Minor fixes

- **Save editor**: on the Gameplan screen, a role you had clicked, such as Captain, stayed
  selected after you went to another team, so clicking one of its players there made him its
  captain. It is now dropped when you leave the team's pitch.
- **Save editor**: dropping a player right beside a teammate on the Gameplan pitch now swaps
  the two, so they no longer end up almost on top of each other. Under rulesets that allow
  illegal formations he still lands where you drop him.
- **Save editor**: the list of unsaved changes could show a change from **No target** to **No
  target**, after a preset was copied, swapped, pasted or imported, or after you put back a
  change of an advanced instruction. It no longer does.
- **Save editor**: in the list of unsaved changes, the X of an advanced instruction or of its
  target could make player 01 the target, if the instruction was changed from or to one that
  targets none of your players, such as Unassigned. Either X now undoes both changes.
- **Save editor**: dragging players who are exactly alike, such as a new team's placeholders,
  among each other could leave a `Player order` row in the list of unsaved changes, whose X did
  nothing. It no longer does.
- **Save editor**: the **Name** box of a team now shows the name's color codes as text (`\x11c`
  and eight hex digits), as a player's does, so you can see and edit them.
- **Compiler and Save editor**: `eyebrow_thickness` in `ingame_face.toml` now takes 0 to 2, as
  PES 2019's Edit mode does, and no longer 3, which the game shows as 0.
- **Compiler**: damaged `.7z` exports no longer take minutes to be reported.
- **Save editor**: with the 4cc Autumn 26 or 4cc Spring 26 rules, goalkeepers rated below their
  target were checked as outfield players, with an outfield player's cards. They are now
  checked as goalkeepers.
- **Compiler**: players with `fpc_on` whose face, boots or gloves models had an error still got
  their look in the save, so the game hid their bodies and showed no model in their place.
  Their look in the save now stays as it was.
- **Compiler**: on PES 2019 to 2021, the thighs of players made on PES 2015's body are no
  longer pulled out of shape.
- **Compiler**: when the kits of a `Full` export shared an unusable texture of `Kits/all/`
  (such as a PNG named `kit.dds`), the team could end up with no kits, or with that texture in
  the game. The placeholder kits put in their place no longer use it.
- **Compiler**: player folders that `players.txt` leaves out no longer bring errors about their
  own files.
- **Compiler**: when an error in `players.txt` leaves the whole export out, its shared boots,
  gloves and faces are no longer reported as linked by no player.
- **Save editor**: Live AATF's mark for a card that the rules require, or for an unused free
  card, now stands on the panel that shows the card. It could stand on Skills or Tricks
  instead.
- **All tools**: picking an entry of a dropdown with the keyboard now closes the dropdown.
- **All tools**: the window no longer flashes white as it closes.
- **All tools**: buttons that open a folder no longer open Documents instead when the folder's
  path holds a comma or `..`, was typed with `/`, or is not a full path.
- **All tools**: Escape in a setting's text box now puts the old text back as it closes the
  settings, where it kept the half-typed one.
- **All tools**: after a fast turn of the mouse wheel over a box, moving the pointer away and
  back no longer changes its value again. Turning the wheel with Shift held and swiping
  sideways on a touchpad no longer change the value either: they only scroll sideways.
- **All tools**: long texts in **Report a problem** now scroll inside their box, where they
  pushed **Save…** out of the window.
- **Help**: searches now start at the top of their results, where they could open halfway down
  them.
- **Help**: tables wider than the Help window now wrap their cells, where their last column ran
  past the window's edge and was cut off.
- **Help**: pressing F1 while a dialog waits for an answer no longer opens the Help window
  underneath it, and pressing it while an update downloads no longer hides the download.
- **Save editor**: when the unsaved changes list or the close prompt is scrolled sideways, the
  lines between its rows no longer run past its left edge.
- **Save editor**: in **Copy/swap stats**, Copy and Swap are now gray while a row has no
  player, as after an undo. They changed nothing then, but the window said that the stats were
  copied.
- **Save editor**: when you open another aesthetics patch after scrolling the first, its list
  now starts at the top, where its warnings are. So do the notes of another team file you
  import, and the previews of **Generate settings.toml** and **Generate in-game face**.
- **Save editor**: the previews of **Generate settings.toml** and **Generate in-game face** no
  longer break long lines, and scroll sideways instead.
- **Save editor**: **Generate settings.toml**, on a file that lists a setting only with a `#`
  before it, now sets it on that line. It added a second line for it, without the comment that
  gives its range.
- **Save editor**: the File menu, when it is long but fits the window, no longer shows a scroll
  bar for a moment as it opens, which moved its shortcuts to the right.
- **Save editor**: the Player menu's help no longer says that **Show default body** shows a
  player hidden by his own model. It doesn't, because it leaves him the model's boots ID.
- **Save editor**: in the unsaved changes list, clicking a changed shirt number now goes to the
  player who wears it, no longer to his team.
- **Save editor**: `Save formation pictures for a range of teams…` no longer writes one picture
  over another when two teams' names differ only in capitals: each file now has its team's ID
  in its name.
- **Save editor**: the Comparator now lets go of its second save once you open that save, or
  write the open one over it. It went on showing the differences from before.
- **Save editor**: if PES or another program writes the Comparator's second save after you
  picked it, the save is now read again before an export and when you come back to the
  Comparator. It used to stay as it was when you picked it.
- **Save editor**: when a rules file has many errors, they are now listed in a box that
  scrolls. They used to push the OK button off the screen.
- **Save editor**: with Live AATF in a window of its own, long ruleset names no longer push
  Copy to clipboard out of it.
- **Save editor**: when a team file holds values that the save's PES version doesn't have, the
  Import window no longer says that the team already holds every value. It also no longer says
  **Applied** once you tick a section that you had left out.
- **Save editor**: the report of `Multi-team AATF…` no longer slows the window down when it
  lists many teams.
- **Ruleset editor**: sections now open at their top, or where you left them, no longer as far
  down as the one before was scrolled. When you open another rules file, it starts at the top
  too, as does its preview.
- **Export upgrader**: the warning about a texture of the team's `Common/` folder
  (`common_reference_kept`) now comes once for each model, no longer once for each material
  that uses the texture.

### Other stuff

- **All tools**: the sidebar no longer opens over a window: Help and a tool's windows now stay
  on top of it.
- **All tools**: the title bar of the window in front, such as Help or the Save editor's
  Comparator, now has the same color as the lists, no longer gray.
- **Save editor**: PES 2017 Texports now carry the 4cc clover as their thumbnail, in place of
  the game's own picture.
- **Save editor and Ruleset editor**: the cards no free allowance covers are now called
  non-free cards, the word 4cc uses, in place of paid cards.
- **Save editor**: Copy/swap stats now says what Copy and Swap move until you use one, and its
  line wraps instead of being cut off.
- **Save editor**: Set all stats and Bump all stats now end in Set and Add, and Kit slot
  assignments in Close, no longer OK.
- **Save editor**: the Comparator, the unsaved changes list and the close prompt now show edit
  flags (`Edited abilities`, say) as on or off, no longer as 1 or 0.
- **Save editor**: the Comparator's refusal of a save of another version now says which version
  to pick.
- **Save editor**: Escape now closes the small window that a click on a player of the Gameplan
  pitch opens.
- **Save editor**: with your PES folder set, the Gameplan pitch and the formation pictures of a
  PES 2017 to 2021 save now show the game's own pitch.
- **Save editor**: in `Team file interchange`, Apply now ends the `Sections` row, and the
  sentence saying the changes stay unsaved until you click Save now shows only after Apply.
- **Save editor**: errors in a Team TOML file's formations, instructions or kit slots now name
  the entry, counted from 1, and its key: `players.2.x` is the second player's `x`.
- **Ruleset editor**: one Ctrl+Z now undoes a whole turn of the mouse wheel over a box, no
  longer one notch of it.
- **Ruleset editor**: when a rules file can't be opened or saved, its problems are now listed
  in plain words, each with its line or its place in the rules first.


## [0.0.2] - 2026-11-18

### Important

- **The Compiler**: added as a first preview, for the /vg/ League 27 on PES 2019.
  It handles a new format of aesthetics export, which includes the savefiles' aesthetics
  settings, and, in addition to CPKs, prepares a savefile patch file with all of the
  aesthetics settings, ready for applying to the official save. More details about the new
  format will be publicized later. This tool's window comes later: to use the compiler run
  `quick_compile.bat`, which keeps the whole report in `compile_log.txt`, or call the exe
  from the command line.
- **Export upgrader**: added as a first preview.
  It upgrades exports made in the old format to the one the Compiler reads, and leaves the
  old export as it was. Its window comes later too: drop an official save onto
  `quick_upgrade.bat` to upgrade every export in `old_exports`, or call the exe from the
  command line.
- **All tools**: added a "Report a problem" button, near the bottom of the sidebar, which
  saves a file to post with a report of something that went wrong. The report includes the
  log, your settings and your own words, and what you did in the Save editor with the files
  it opened and wrote. This helps with reproducing and fixing the issue.
  For now, information is lost when you close the program, so keeping it open while you work
  until you're finished is recommended, in case any issues arise in PES.
- **Save editor**: added a toggle, placed to the left of the player's or team's name, which
  switches between three screens: Stats, Appearance, and Gameplan.
  Appearance, previously a collapsed section under the stats, is now a screen of its own.
- **Save editor**: a Team TOML export now opens by saying what the file is, and that a key
  left out of it changes nothing on import. A player's shirt number is now `shirt_number`,
  since `number` read as his ID. The file's numbers now read as the game and the Save
  editor show them. Form, injury resistance and weak foot are one higher than before. The
  starting eleven, the bench, the set-piece takers, the captain and an instruction's target
  count roster slots from 1, as the `[players.NN]` tables do, and a marked opponent is his
  starter, 1 to 11; 0 means nobody. The tactics' style keys now use the game's names. A
  file exported by 0.0.1 reads these values wrongly: export it again.
- **Save editor**: the values in General info and Other stats have been rearranged so that
  General info only holds non-tactical values (name, age, etc.) and the new Main stats panel,
  which replaces Other stats, holds the rest. This was required to optimize the upcoming
  Squad view, a grid showing every player in a team.

### Useful

- **Save editor and Ruleset editor**: the sidebar's PES version box is now empty and disabled
  while either tool is shown, since it's not used by either of them.
- **All tools**: wheel down now moves a slider or a toggle to the right, and a dropdown to
  the item below, with the inverted scrolling setting on or off. That setting, renamed to
  Invert number scrolling, now applies to number boxes only, the box beside a slider
  included. If you had Invert value scrolling ticked, tick the new one in Settings.
- **Save editor**: the recent saves are kept between runs, the last 10, each named by
  its version, folder and file name (`[PES 2021] backups\EDIT00000000 - VGL26`).
- **Save editor and Ruleset editor**: the toolbar is now a menu bar, with `Open…`, `Save` and
  `Save as…` in the File menu, and Undo and Redo in the Edit menu.
  In the Save editor, the File menu starts with `Open…` (Ctrl+O, until now `Choose file…`),
  `Save` and `Save as…`, which now has Ctrl+Shift+S. The saves found in Documents and the
  recent saves follow, each under its own heading. Below them are `Close save` (Ctrl+W), which
  closes the save and brings back the list of saves, and `Exit` (Ctrl+Q), which closes the
  window. Its Edit menu also has Copy and Paste, which do the same thing as pressing Ctrl+C
  and Ctrl+V.
- **Updates**: the "new version available" dialog now has an Update now button, which
  downloads and installs the update. The program mentions newer versions when run in the
  command line as well. The window checks each time it starts and every 5 minutes while it
  stays open, so the setting for the time between checks is gone.
- **Save editor**: radio buttons at the bottom of the team dropdown narrow the list to the
  4cc, VGL or Invitational teams.
- **Save editor**: Copy stats and Swap stats are now one window, `Copy/swap stats`
  (`Copy/swap stats…` in the Player menu), which stays open: pick the source once, then
  click each player in the list to copy onto.
- **Save editor**: Ctrl+V now pastes what Ctrl+C copied (a player's stats, a Gameplan, a
  tactics preset or a formation) into another Save editor window too, and even into a save of
  another PES version opened in the same window.
- **Save editor**: the status bar now says what Save, Save as, Output rosters to TSV, Ctrl+C
  and Ctrl+V did after you use them.
- **Save editor**: each row of the unsaved changes list and of the close prompt now has an ×,
  which puts that one change back. In the list, a click on a row's item now switches the
  screen to its player or team. A player dragged in the player list now shows there as a
  single `Player order` row, instead of a bunch of individual stat changes.
- **Save editor**: added the button `Save a picture of the formations…` to the Team menu:
  it saves a PNG of the team's formations, a row per preset, to check its shapes or share
  them, optionally with each preset's settings beside its row; the notice that follows has an
  Open folder button.
- **Save editor**: added the button `Save formation pictures for a range of teams…` to the
  Savefile menu: it saves a formation picture for every cup team between the picked two, into
  one folder. Clicking Stop ends the run and keeps the pictures already saved.
- **Save editor**: added a Portraits checkbox above the pitch image: unticking it hides
  the portraits so the formation's shape is easier to see.
- **Save editor**: the Player menu's FPC button now says what Ctrl+I will do: `Hide default
  body (Enable FPC)` or `Show default body (Disable FPC)`.
- **Save editor**: a team's Stadium ID can now be edited on every version and its Manager ID
  from PES 2017 on, and Team TOML files now carry them.
- **Save editor**: on a PES 2017 to 2021 save, Numbers in attack and Numbers in defence are
  now named Auto attack level and Auto defence level, since the game is said to use them only
  with the automatic attack and defence levels. They can now be changed only when the ruleset
  allows illegal formations and the team's Attack/defence levels setting, in Automatic
  settings, is enabled.
- **Ruleset editor**: the Event logo can now be a JPEG XL file (`.jxl`).
- **Help**: a What's new chapter now holds this list.
- **Save editor**: the Appearance screen now fits the window without scrolling, and its
  settings are divided into titled groups.
- **Save editor**: Star rating and Playing attitude now count as part of a player's look: his
  team's export carries them, Copy/swap stats leaves them as they were, and the Comparator
  lists them, and every motion, under Aesthetics. A team TOML file now keeps them under
  `appearance.presentation`, as `star_rating` and `playing_attitude`.
- **Save editor**: Nation is now a dropdown of the nations the save's PES version has, each
  written after its ID; typing an ID in the open list picks it.
- **Save editor**: a Pitch | Left | List toggle under the Playable positions heading shows the
  13 positions as they stand on the pitch, as the same rows from one left edge, or one
  position a row, and the choice is remembered.
- **Save editor**: with no save open, a new welcome popup shows up, which offers `Open…`,
  the saves found in Documents (the newest of each version with its shortcut) and the
  recent saves.
- **Save editor**: in `Team file interchange` (the Team menu's `Import / export team
  file…`), a new button under `Import into` selects the team the picked file was exported
  from, so you can import back onto it without looking for it in the list.

### New checks

- **Save editor**: on a PES 2017 or PES 2019 save, Live AATF and `check-aatf` now warn about a
  formation the game's own screens cannot make, naming the preset, the formation and the
  players, unless the ruleset allows illegal formations.

### Fixes

- **Save editor**: the Attacking zone setting, now named Attacking area, showed Centre and
  Wide the wrong way round, in the editor and in Team TOML files: a team set to Wide played
  Centre in the game. It now matches the game.
- **Save editor**: a PES 2017 Texport written and imported into an invitational slot showed
  nobody in the kick-off screen's Starting Lineup, because the manager ID wasn't being
  written. Texports now include the manager ID, as the game writes them.
- **Settings**: with two windows open, a setting changed in one is no longer undone when the
  other changes one of its own.
- **Save editor**: the unsaved changes list and the close prompt no longer scroll slowly
  after several teams are imported.
- **Save editor**: a starter's overall rating on the Tactics pitch could be up to 7 off PES
  2017's when his Kicking Power and Swerve, or his Body Control and Physical Contact, were far
  apart. It now matches.

### Minor fixes

- **Save editor**: the Wrist tape left and right dropdowns now list the game's four colors,
  Strip color, White, Black and Beige, where they offered the numbers 0 to 7. An export's
  `settings.toml` names the four in its comment, and the Compiler refuses 4 to 7 there,
  which the game never offers.
- **Save editor**: `apply-patch` writing over its own save with no player to apply no longer
  replaces the previous `.bak`.
- **Save editor**: on the Gameplan screen, a player dragged onto another in the bench list
  swaps places with him, as in the starting eleven, instead of shifting the players in
  between.
- **All tools**: resizing the window no longer makes its contents jump on every step of
  the drag.
- **Save editor**: Up and Down now walk the player list again after Page Up or Page Down left
  a Tactics slot popover open.
- **Save editor**: after opening another save, medal outlines and Cards used badges no longer
  show the previous save's for a moment.
- **Sidebar**: in a short window, the tool entries now scroll, and Report a problem, Help and
  Settings now stay pinned below them.
- **All tools**: on Windows, a Shift+click or a middle click on the program's taskbar button
  now opens another window properly.
- **All tools**: a click between two entries of a menu or dropdown list no longer closes it
  with nothing picked.
- **All tools**: menus, dialogs, dropdown lists, text fields and the update's progress bar
  now share one corner rounding again.
- **Save editor**: an event logo that opens the event's page is now framed like a button while
  the pointer is on it, as the 4cc logo is.
- **Save editor**: Undo, Redo and the × of a `Player order` row now keep a moved player
  selected, instead of switching to whoever took his place in the list.
- **Save editor**: the unsaved changes list now grows as wide as its longest row, up to the
  window's width, instead of stopping at 640 points.
- **Save editor**: the filter box now matches an ID from its start, so `820` lists team 820
  and its squad, instead of every player whose ID holds 820 somewhere.
- **Save editor**: Page Up and Page Down now bring the team row they select to the top of the
  list, with its players under it.
- **Save editor**: on the Gameplan screen, a held player rated A or B at no position now
  darkens the whole pitch, as in the game.

### Other stuff

- **Command line**: `--log-file <FILE>` now keeps everything a run prints in a file, a crash's
  message included, and leaves Info messages out of the console.
- **All tools**: an open dropdown list can now hold more items before it scrolls.
- **All tools**: switched to the GitHub color palette: warnings are now amber instead of
  orange and errors a softer red, so the two stand apart. The success green and the link blue
  changed with them, and on the light theme links are easier to read.
- **All tools**: checkboxes, radio buttons, number boxes, dropdowns, toggles and buttons now
  have a thin outline, so an empty box or the unpicked side of a toggle no longer blends into
  the background.
- **All tools**: on the light theme the background is now a shade darker, so boxes and buttons
  stand off it, and a number box now looks like a text box.
- **Save editor**: a Team TOML imported onto another team now keeps that team's own manager,
  instead of giving it the manager of the team the file came from. A file naming any other
  manager still sets him.
- **Save editor**: a starter moved on the Tactics pitch now stays inside the area the game's
  Formation screen allows, so an edit can no longer make a formation Live AATF warns about.
- **Save editor**: a player dragged in the player list now moves with the pointer, and a line
  shows where he will land.
- **Save editor**: on PES 2015 and PES 2016, the Substitution dropdown now also offers Very
  early, as those games' own screens do.
- **Save editor**: exporting a Team TOML now suggests the team's name for the file (`f.toml`
  for /f/) instead of the team's ID.
- **Save editor**: the Comparator now shows each difference in three columns: Item, Picked
  save and Open save.
- **Save editor**: the portraits and Set PES path now follow the open save's PES version, not
  the sidebar's, and no warning says the two differ. The file picker starts in the folder of
  the last save opened.
- **Save editor**: while a row of the starting eleven or the bench is dragged over a
  player on the Tactics pitch, that player is now marked as a target, so you see who the drop
  swaps out.
- **Save editor**: picking the selected player's own team in the team dropdown now keeps him
  selected, instead of selecting the team's row.
- **Save editor**: in General info, Shirt now reads Shirt name, and in the team view Short,
  Col. 1 and Col. 2 now read Short name, Color 1 and Color 2.
- **Save editor**: the formation settings now use the game's names.
- **Save editor**: the player list's team rows now stand out more from its player rows.
- **Save editor**: the column heads of the unsaved changes list are no longer dimmed.
- **Save editor**: the text of `Team file interchange` is no longer dimmed.
- **Save editor**: the name of a field which the save's PES version lacks is now dimmed with
  its control, and hovering it names the first version that has the field.
- **Save editor**: Live AATF's mark on a panel of the Stats screen now stands after its title,
  and on Skills after the Cards used badge.
- **Save editor**: in a Team TOML export, the comment beside `skills` now says how a skill's
  name is spelt.
- **Save editor**: the note about wrist or ankle taping under a hidden body now says to take
  the taping off unless it is meant to show up.
- **Save editor and Ruleset editor**: the name color findings, the ruleset summary and the
  hair color comment in `settings.toml` now spell "color", as the rest of the program does.


## [0.0.1] - 2026-11-03

- **Save editor**: the first preview, for the DBC7's managers on PES 2017: players, teams and
  tactics, the aesthetics patch, the roster sheet, Live and Multi-team AATF, the Comparator,
  undo and redo, the unsaved-changes list, and a command line for batch work.
- **Ruleset editor**: a work-in-progress look at the new cup rules format (4ccrules).
