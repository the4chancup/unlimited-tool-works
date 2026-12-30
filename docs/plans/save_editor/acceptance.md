# Unlimited Tool Works: Save editor plan: Acceptance

> **Plan:** work not built yet (the open phase's sections may be partly built). What the suite does now is described in `docs/spec/`.

## Acceptance

What exists of this is in `spec/save_editor/acceptance.md` "Acceptance", whose rules (format, the fixture
saves, a team or player named by its id in them) these scenarios follow; IDs continue the
spec's numbering.

**Phase 8 scope.** Phase 8 delivers the view and the `session/` wiring only it drives (undo,
selection, recent files, the FPC toggle, AATF quick actions), in the five slices of `README.md` "Build
order and verification".

What a scenario observes is:
- what a frame draws, through the headless harness (the frame's AccessKit nodes, a click or a
  drag as pointer frames, keyboard shortcuts as key events; a color, which no AccessKit node
  carries, is read back from the view state the frame paints from);
- the file written by Save;
- and the session's model.

`manual` marks only what needs a display, a native dialog or a running game. "The save" is
the fixture save of the version named, PES 21 unless the scenario says otherwise, copied under
the test's own folder; save discovery is pointed at a Documents folder under that folder,
never the developer's.

An operation's outcome in the file is its own specification's where one exists (a patch's,
`SE-PAT`; a tier's values, `spec/aatf_rules.md` `apply_tier`; a Team TOML's, the CLI's
export); these scenarios observe that the view reaches the same operation and shows its
result. The operations with no command, which the spec's Phase 5 scope left to the view (the
quick actions, the player and team operations, the tactics copies, the Texport and legacy
imports, generation), get theirs here.

```
SE-GUI-01  GIVEN the save
           WHEN it is opened from the view (Open, or its entry in the discovered-saves list)
           THEN the team selector lists its teams and All teams, the player list shows each player's
                place in the roster, position and name with the name's color codes rendered as colors under
                its team's row, and the player view's first line is the selected player's id
                and name, its color codes rendered as colors, over his General info fields
SE-GUI-02  GIVEN the PES 17 save open on team 701
           WHEN a name, shirt name or id of a player of another team is typed in the filter box
           THEN the list shows the matching players across all teams, matched on the
                color-code-free display name, and selecting one shows him
SE-GUI-102 GIVEN the PES 2021 save open on All teams
           WHEN `820` is typed in the filter box
           THEN the list holds team 820's row and its whole squad, and no player of another
                team (not 74820, not 78201); WHEN `8200` is typed THEN team 820's row and its
                players 01 to 09; WHEN `82005` is typed THEN team 820's row and its player 05
                alone; WHEN `2001` is typed THEN no row for player 72001 or 82001
SE-GUI-46  GIVEN the PES 17 save open on team 701, All teams picked in the team selector
           WHEN part of team 718's name that none of its players' names, shirt names or ids
                holds is typed in the filter box
           THEN team 718's row heads every one of its players; WHEN that row is double-clicked
                THEN the selector shows team 718, the filter box is empty, the list holds team
                718 alone and its row is selected; a team row's tooltip reads `Double-click to
                filter to this team`
SE-GUI-03  GIVEN the save open
           WHEN a player's ability value is edited in the player view
           THEN his list entry carries the unsaved-changes dot, the file is unchanged until Save
                (Ctrl+S or the File menu's Save), and after Save the reopened file holds the
                value with the dot gone
SE-GUI-04  GIVEN two edits made in order
           WHEN Undo is invoked (the Edit menu's Undo or Ctrl+Z), then Redo (its Redo or
                Ctrl+Y)
           THEN the second edit's field returns to its earlier value and the first's stays,
                then the second is reapplied; the file changes only on Save; GIVEN nothing
                to undo THEN the Edit menu's Undo is disabled, and its Redo with nothing to
                redo
SE-GUI-05  GIVEN the save open with unsaved changes
           WHEN the window is closed, or another save opened
           THEN a prompt offers to save, discard or cancel over a table of the changes, one
                row per changed field (GIVEN a player's Height and Speed edited and a third
                field edited then undone THEN two rows, each naming him and the field with its
                old and new value as the view shows them); cancel, or a click outside the prompt,
                closes it and leaves the session as it was; save writes the edits to the open
                file, then closes or opens the other save; discard closes or opens it and the
                open file is unchanged; WHEN no other file is picked after Discard THEN the save
                stays open with its changes; GIVEN the
                Compiler's view active when the window is closed THEN the close waits,
                the Save editor becomes the active view and shows the same prompt;
                GIVEN the write behind Save refused THEN the prompt stays up and the save
                unsaved, the refusal's dialog over the prompt, its OK clickable; GIVEN a dialog
                about a rules file open when the window is closed THEN the prompt stands over it,
                its answers clickable;
                the prompt holds its heading, the table and the three answers, no other
                line; the players' rows come first, a player on no cup team's roster
                after the others and those in ID order, then the teams' rows; a colour's
                old and new values each draw their swatch before their numbers; a row's item
                takes no click; GIVEN a 52-letter name's row THEN that row is one line
                and the prompt at least as wide; GIVEN a 150-letter name's row THEN the
                prompt is nine tenths of the window wide and the table scrolls sideways
SE-GUI-73  GIVEN the save open and team 701's player on slot 04 dragged onto slot 07
           WHEN the unsaved changes list or the close prompt is opened
           THEN the move is one row, item team 701's name, label `Player order`, its old value
                the slots 04 to 07 with the players the file has on them and its new value
                the same slots with the players now on them, one slot per line and the
                row as high as its slots, and no player has a row;
                GIVEN the moved player's Height then edited THEN the list holds that row
                and his one Height row, old and new values his own; GIVEN both undone THEN
                the list is empty; GIVEN a player's Height edited, then that player dragged
                to another slot, then the drag undone THEN the list holds the Height row
                alone, under the player it was edited on;
                GIVEN a second, separate pair of the team swapped THEN the list holds two
                `Player order` rows; GIVEN the save written THEN the list is empty and a
                later move's row compares against the written order;
                GIVEN the team's Team TOML exported, with every player's edited-player flag set,
                three of its players then moved round and the
                file imported THEN the list is empty, a Height edited on one of the three
                lists that row alone, and boots that a compile then gives each of them stay
                his own after Reload and Save; GIVEN the edit and the import undone THEN the
                `Player order` row is back; WHEN that file, with another Height for one of the
                three, is imported THEN the list holds his Height row alone;
                GIVEN two players alike on slots 01 and 02, then 01 dragged onto 03 and 03
                onto 02 THEN every slot holds what it did and the list is empty; GIVEN the
                Height of both set to one new value before those drags THEN the list holds
                their Height rows and no `Player order` row
SE-GUI-74  GIVEN the unsaved changes list open with a player's Height row, a team's Support
           range row and a `Player order` row
           WHEN the X at the end of the Height row is clicked
           THEN the player's Height is the file's again, the list stays open without that
                row, and one Undo sets the Height back to the edited value; the same for the
                Support range row; GIVEN the X of the `Player order` row clicked THEN every
                player of that group is back on his place in the file, an edit made on one of
                them after the move still his; GIVEN the
                last row's X clicked THEN the list closes and the save is clean; GIVEN a
                row wider than the list, the list scrolled sideways to its end THEN every
                X stands where it stood, at the list's right edge; every X is drawn in the
                error red, centred under the header row's `Undo`, in the list and the close
                prompt alike, with a frameless button's hover fill behind it under the
                pointer and none otherwise; GIVEN the close prompt open over the same three
                rows WHEN the
                Height row's X is clicked THEN the prompt stays open over the other two,
                its items take no click, and Cancel then Undo sets the Height back to the
                edited value; GIVEN the prompt's last row's X clicked THEN the prompt goes
                on as for a clean save: the window closes, or the other save opens, and
                the file is unchanged;
                GIVEN an instruction changed from Unassigned to Defensive WHEN the X of its
                Target row is clicked THEN the instruction is Unassigned again and neither
                has a row; GIVEN a preset with Unassigned copied over a Defensive that has a
                target WHEN the X of the instruction's row is clicked THEN both are the
                file's again; GIVEN one changed from Counter Target to Defensive, and its
                target too, THEN each row's X puts back its own part alone
SE-GUI-43  GIVEN the save open with a player's Height and Speed edited and team 701's colour 1
           edited
           WHEN the toolbar's `• unsaved changes` is clicked
           THEN a popup under it lists SE-GUI-05's table (three rows: the two fields named
                with the player, old and new values as the view shows them, and the colour
                whose old and new values each draw their swatch before their numbers) and none of
                the prompt's save, discard and cancel; a click outside it, Esc, a second click
                on the label or another edit closes it; GIVEN the Edit menu's Undo chosen
                THEN it closes and a click on the label reopens it two rows long; a thin
                line parts each row from the next; GIVEN the Height row's item clicked THEN
                the player view shows that player and the list stays open; GIVEN the colour
                row's item clicked THEN the team view shows team 701; GIVEN the pointer over the label THEN it is the pointing
                hand, the tooltip `Lists the changes since the save was opened or last
                saved`; GIVEN team 701's 23 players' heights edited THEN the popup's rows stop
                at 240 points and scroll; GIVEN a 52-letter name whose row is wider than
                the room right of the label THEN the popup is as wide as that row, its right
                edge 8 points inside the window's and its left edge left of the label, and
                nothing scrolls sideways; GIVEN the window narrower than that row THEN the
                popup spans the window less 8 points at each side and its table scrolls
                sideways
SE-GUI-06  GIVEN a PES 17 save
           WHEN the player view is drawn, its Appearance section open
           THEN the stronger hand control (Main stats) and the star and playing attitude
                controls (Appearance's Presentation group) are disabled with a tooltip naming the
                first version that has them, in the same place as on a PES 21 save, where they
                are enabled; GIVEN a save of any version, the aesthetics editable THEN an edit
                flag that the version does not store is off and disabled in place: Motion on
                PES 15, its tooltip `PES 16+`, and Base copy from PES 19 on, its tooltip
                `PES 15 to 18 only`
SE-GUI-07  GIVEN the save open with "Aesthetics from exports" on
           WHEN the Appearance screen is drawn
           THEN its values, the Presentation group's included, are disabled with the line
                saying the team's export owns them and the patch step; WHEN "Edit aesthetics anyway" is switched on THEN they are editable, and the
                switch is off again at the next start of the tool
SE-GUI-08  GIVEN the save open on a team
           WHEN player 02 is dragged above player 01 in the list
           THEN the list shows the new order, and after Save slot 01 still holds player
                `team id × 100 + 01`, whose record (name, stats, appearance but the face and
                hair) is the one player 02 had, and the other way round; the roster's ids and shirt numbers are as they
                were, and the AATF check reports no `RosterOrder` error for the team; GIVEN
                All teams picked THEN the same drag has the same outcome, and WHEN player 02 is
                dropped on a row of the next team instead THEN nothing moves; WHEN the drag is
                undone, then redone, or put back with the X on its `Player order` row THEN
                the moved player stays selected, in whichever slot the step puts him; GIVEN
                players selected together when the step runs THEN each of them stays
                selected, in whichever slot the step puts him
SE-GUI-09  GIVEN the official ruleset active
           WHEN Make Gold is clicked on a player
           THEN his fields hold the Gold tier's values as `aatf::apply_tier` sets them
                (`spec/aatf_rules.md`), as one undoable edit, and check-aatf then reports no
                violation of the Gold tier's targets for him; GIVEN a tier with a name
                colour THEN his edited flag is set too, also when his name has that colour
                already; GIVEN a tier with none, which takes another tier's colour off his
                name, THEN the flag is set; GIVEN a tier with none and a name it leaves as it
                was THEN the flag stays as it was; GIVEN the VTL11 ruleset active
                (bundled, `aatf/rulesets/vtl11.rhai`) THEN the quick actions are Make Gold,
                Silver, Regular and Buffed in that order, no Bronze or Goalkeeper, and Make
                Silver sets VTL11's Silver values (rate 89, not the official 92); WHEN 85 is
                typed into Set stats' number and Set stats clicked THEN every ability stat the
                version has reads 85 and weak foot, form and injury resistance are unchanged,
                as one undoable edit, and a typed 120 settles at 99 (the number is 40 to 99)
SE-GUI-10  GIVEN the save open and a team's row clicked
           WHEN the team view is drawn
           THEN its title is the team's ID and name, then come its name, short name and
                colors, the manager and stadium IDs and a `Kit slots…` button, the slots
                themselves left to its dialog; WHEN `ltz` is typed as the short name THEN the
                team holds LTZ, one undoable edit; WHEN its name, a color or the manager ID
                is edited and the save saved THEN the reopened file holds the values;
                GIVEN #FF8000 picked as color 1 THEN the
                reopened team's color 1 is (63, 32, 0) and the team view shows it as
                `63 32  0`, its row's first swatch that color; GIVEN a color stored as (32,
                20, 30) THEN its picker's R, G and B fields read 32, 20 and 30; WHEN 33 is
                typed in its R field THEN the stored red is 33, the other two unchanged; WHILE
                a color is dragged in the picker THEN the numbers beside it are the color under
                the pointer; GIVEN a name with a color code THEN its box shows the code as typed
                text (`\x11c` and its digits), and one typed there is stored as the game stores it
SE-GUI-11  GIVEN a player without FPC, his Appearance section open, and the aesthetics
                editable (the setting off, or on with "Edit aesthetics anyway" switched on)
           WHEN Ctrl+I, or Hide default body, is used
           THEN his record carries the hide preset's values and the Appearance section reads
                "The default body is currently hidden"; Ctrl+I again, or Show default body, gives him the show preset's; GIVEN a player
                whose boots ID is 627 THEN hiding keeps 627; Hide default body (Enable FPC) applies the
                hide preset to every player of the team; a strip setting that breaks hiding is
                listed in the Appearance section as an interference finding
SE-GUI-12  GIVEN the team view's Tactics on preset 1, and /vg/ League 27, which does not allow
                illegal formations, the active ruleset
           WHEN a pitch player is dragged to another spot
           THEN the slot's position is the drop point after snapping, undoable, and the saved
                file holds it; WHEN a bench player is dragged onto a pitch player THEN the two
                swap; WHEN a pitch player is dropped on another on Kick-off THEN the two slots'
                positions and spots are exchanged in preset 1's Kick-off alone, the starting
                eleven, the other two formations and presets 2 and 3 unchanged; WHEN one held by the
                edge of his portrait would stand within 8 units across and 2 up or down of a teammate,
                the pointer over nobody or over the keeper, THEN that teammate carries the swap's brackets, and the
                release exchanges the two the same way; WHEN an XI row
                is dropped on another THEN the two players are exchanged in the starting
                eleven, every formation unchanged; WHEN a set-piece role is assigned from the palette THEN the taker field
                holds that player; WHEN "players to join attack" is in its assignment mode and
                two pitch players are clicked THEN those two are the setting's players
SE-GUI-112 GIVEN the PES 21 save's team 701 (/3/) on preset 1, Defence 1 set to Counter
                Target and its target picked: the starter of formation slot 5
           WHEN he is made the keeper
           THEN the target reads Unassigned, and the saved file still holds his index there;
                WHEN the target is picked again THEN every pitch player but the keeper
                carries the candidates' corner brackets, and a click on the keeper leaves the
                target Unassigned and the pick armed; GIVEN Attack 1 set to Defensive THEN
                the keeper carries them too, and a click on him makes him its target
SE-GUI-120 GIVEN the PES 21 save's team 701 (/3/) on Tactics, and the captain's chip clicked
           WHEN team 718's row is clicked and then a marker of its pitch
           THEN the marker's popover opens and no captain changes, and so it does after a player's
                row and team 701's again; GIVEN an instruction's target chip clicked WHEN another
                preset is picked, or its instruction changed to Unassigned, THEN a marker's click
                opens its popover and no target changes;
                GIVEN "Join the attack" armed WHEN a player is clicked and Ctrl+Z pressed THEN the
                mode is still armed; GIVEN a marker's popover open WHEN Escape is pressed THEN it
                closes; GIVEN its position list open, or a number half typed in X or Y, THEN the
                first Escape closes the list or ends the typing, the popover staying
SE-GUI-42  GIVEN the PES 21 save's team 718 (/f/) on preset 1's Kick-off, that formation and
                its LMF PARTY HARD's overalls and ratings (LMF A and LWF A) set from the
                draft's PES 21 sample save (the fixture's teams carry a fresh save's
                defaults), PARTY HARD at (20, 26), and /vg/ League 27, which does not allow
                illegal formations, the active ruleset (for the PES 17 save's team below
                too)
           WHEN he is pressed on his portrait and held
           THEN the pitch outside x up to 20.5 from y 15.5 up is darkened, and moving the pointer
                moves his marker a whole unit at a time, the pressed point of his portrait
                under the pointer within a unit; WHEN he is held at (30, 26) THEN his badge
                reads AMF; WHEN he is then released at (19, 20) THEN his slot holds (19, 20)
                and LMF, one undoable edit; WHEN his popover is opened at (20, 26) THEN its
                Position combo lists CMF and LMF alone, and WHEN its Y is set to 36 THEN he is
                an LWF; GIVEN the PES 17 save's team 702 (/a/), its CF COWBOY BEBOP (70223,
                rated SS A and CF A) at (40, 45) WHEN he is held at (42, 30), clear of his
                teammates' markers, THEN his badge reads AMF, and WHEN he is held back at
                (40, 45) without a release THEN it reads CF; WHEN he is released at (42, 30)
                THEN he is an AMF, and WHEN he is then dragged to (40, 45) THEN he is a CF;
                WHEN he is instead released at (42, 30), then at (42, 37) (an SS), then
                dragged to (40, 45) THEN he stays an SS; WHEN an outfielder is held with the
                pointer below the pitch THEN his badge stands on y 4, and WHEN he is released
                on the grass there THEN his slot holds y 4; WHEN his popover is opened at y 4
                THEN its Y's ⏴ is disabled; WHEN he is held with the pointer above the
                pitch, left of it and right of it THEN his badge stands on y 47, x 5 and
                x 99, and WHEN he is released on the grass at each THEN his slot holds it;
                WHEN his popover is opened at (99, 47) THEN its X's ⏵ and its Y's ⏵ are
                disabled, and at x 5 its X's ⏴; GIVEN a slot stored at x 2 WHEN its popover's
                X's ⏵ is clicked THEN it holds x 5; GIVEN a slot stored at x 110 or 200 (a
                hand-edited save) WHEN its popover is open THEN its X reads the stored value
                and drawing it changes nothing
SE-GUI-45  GIVEN the PES 17 save's team 702 (/a/) on preset 1's Kick-off, its CF COWBOY BEBOP
                (70223) at (40, 45), and DBC7, which allows illegal formations, the active
                ruleset
           WHEN he is held at (42, 30), clear of his teammates' markers
           THEN his badge reads CF, and WHEN he is released there THEN his slot holds (42, 30)
                and CF, one undoable edit; WHEN he is held with the pointer below the pitch
                THEN his badge stands on y 0, and WHEN he is released on the grass there THEN
                his slot holds y 0; WHEN his popover is then opened THEN its Position combo
                lists the twelve outfield positions, CB to CF, and its Y's ⏴ is disabled, and
                WHEN its Y's ⏵ is clicked THEN his slot holds y 1; WHEN LB is picked THEN his
                slot holds LB, its X and y 1 unchanged, and WHEN its Y is then set to 36 and
                its X to 60 THEN his slot holds LB at (60, 36); WHEN he is
                held over the SS's marker at (64, 42) THEN his badge reads LB at full opacity
                and the SS carries no corner brackets, and WHEN he is released there THEN his slot
                holds LB at (64, 42) and the SS's slot is unchanged; WHEN the active ruleset is then switched to
                /vg/ League 27, which does not allow them, and he is held at (42, 30) THEN
                his badge reads AMF, as in SE-GUI-42, and his slot is as he left it; GIVEN
                DBC7 again and a slot at x 104, the grid's end, WHEN its popover's X has the
                keyboard and Up is pressed THEN the slot still holds x 104
SE-GUI-71  GIVEN the PES 17 save's team view on Tactics, and /vg/ League 27, which does not
                allow illegal formations, the active ruleset
           WHEN Formation settings is drawn
           THEN the two numbers are labelled Auto attack level and Auto defence level, their
                choices disabled, the stored one still shown as picked, a click or a wheel
                step over them changes nothing, and their tooltip reads "Not editable in the
                game from PES 2017 on", whether Automatic settings' Attack/defence levels is
                on or off; the same with no ruleset active, and on a PES 21 save; WHEN the
                active ruleset is DBC7, which allows them, and Attack/defence levels is off
                THEN the choices are disabled with the tooltip "Used only while
                Attack/defence levels is on, in Automatic settings"; WHEN Attack/defence
                levels is then switched on THEN the choices are enabled: a click on Many of
                Auto attack level stores 3 and the unsaved changes list names the change
                "Auto attack level"; GIVEN a PES 16 save under /vg/ League 27 THEN the two are
                labelled Numbers in attack and Numbers in defence and their choices are
                enabled
SE-GUI-13  GIVEN the save open and a second save of the same version picked in the comparator
           WHEN the panel is drawn
           THEN it lists, per team and per player, the differences `diff <picked> <open>`
                reports (the open save with its unsaved edits, in the list and in the
                export), each row under the label its field's view draws it with and with
                its values as that view shows them (a field no view shows is named in words
                from the report's name, its stored values kept, but an edit flag's, which
                read on or off); the All / Gameplay / Aesthetics toggles and the team filter
                narrow them; Export writes the text `diff <picked> <open>` prints for the
                toggled scope, whatever the team filter; clicking a row of a player the open
                save rosters selects that player (one only in the picked save, or on no
                roster, is listed and not clickable); each player's rows stand under the
                head `Player <id> - <number> - <name>`, the id and hyphens in the weak colour;
                each row draws its label, the picked save's value and the open save's in
                three columns, at 4, 202 and 410 points from the row's left, under one head
                row `Item`, `Picked save`, `Open save`, and no arrow; a value wider than its
                column is cut with an ellipsis, and its row's hover then holds the whole row's
                text above the click hint; dragged to its narrowest, the window keeps the
                three heads whole, `Open save` ending at the row's right inset, and each value
                too wide for its column cut with an ellipsis; a comparison with no field row
                (players in one save alone) paints no head row;
           GIVEN a save of another version picked THEN it is refused naming both versions;
           GIVEN the open save's own file picked through `Browse…` THEN it is refused, and nothing is
                picked;
           GIVEN the picked save written by another program WHEN Export is clicked THEN the
                export holds what the file holds now; WHEN the window is closed and opened
                again, or another tool shown in between, THEN the list does too;
           GIVEN the picked save opened, or the open save written over it, THEN nothing
                is picked and the window asks for a save;
           GIVEN the pointer over a line that a click does nothing on (a team's heading, a player on
                no roster) THEN no outline is drawn round it;
           GIVEN the game's own save of the open save's version and recent saves of that version and
                of another, the open save among them WHEN the Second save list opens THEN it lists
                `(pick a save)`, the game's save, then the recent saves of that version, newest first,
                each once and the open save left out, each as its folder and file name hovering its
                full path, then `Browse…` under a separator, which picks any other file; the list
                is built when it opens and kept until it closes, so a save written meanwhile is
                listed the next time; a click on a listed save picks and compares it, the one
                already picked included, and a click on `(pick a save)` changes nothing; the wheel
                over the closed dropdown steps through `(pick a save)` and the saves, stopping at
                both ends, each step acting as a click on the row it lands on; the closed dropdown
                is at least as wide as
                `(pick a save)` and `Browse…`; with nothing picked the
                panel reads `Pick a save of the same version to compare against.`, and a picked
                file that does not open shows its error in that line's place;
           GIVEN team 734 picked in the team filter WHEN another save is opened THEN the
                filter reads All teams; WHEN the same path is picked again after the file changed on
                disk THEN the panel lists the new differences; WHEN Export writes diff.txt
                THEN the panel reads `<path> written` and the status bar's notice
                `diff.txt written`, and WHEN it names a folder that does not
                exist THEN a dialog titled `Cannot export the differences` names the path
SE-GUI-14  GIVEN (after Release 0.1.0) the transplant panel, a donor save, one of its teams and
                that team's export in the exports folder, slots 03 and 07 checked
           WHEN Preview, then Apply
           THEN the preview lists the two folders' settings.toml and, where a folder holds
                one, its ingame_face.toml, with each changing key old → new, and Apply writes
                exactly those keys, the files' other keys and comments untouched; GIVEN a checked slot with no folder in the export
                THEN the run is refused naming the slot, and nothing is written
SE-GUI-15  GIVEN the PES 17 save open and no ruleset imported
           WHEN the toolbar's ruleset dropdown is opened
           THEN it stands left of the Live AATF toggle, whether Live AATF is on or off, and
                lists the built-in rulesets by their descriptions, then `Import rules file…`
                under a separator, and no toolbar menu holds an entry that opens an AATF panel
                (the Savefile menu's Multi-team AATF…, SE-GUI-41, opens a report dialog over a
                range of teams); WHEN another
                ruleset is picked THEN the quick actions and the Cards used badge are that
                ruleset's on the next frame, Live AATF's list drops the old ruleset's rows on
                it and shows the new ruleset's when its check returns (SE-GUI-32 for the setting it
                writes); WHEN the wheel turns over the closed dropdown THEN it
                steps between the rulesets and never runs Import rules file…; WHEN Import rules
                file… picks a file the loader refuses THEN a dialog lists its findings, each
                with its line and column or key path, nothing is copied and the list is as it
                was; WHEN it picks a clean file named like no built-in THEN the file is copied
                into the data folder's `rules/`, listed under a separator with an × after its
                text, a button named `Remove <text>` (a description longer than any built-in's
                ends before the ×), and picked;
                WHEN a file of the same name and description is imported again THEN it
                replaces the earlier import with no question, the notice reading `<label>
                imported, replacing the earlier import.`, and one row remains; WHEN any other
                file whose name or description an earlier import has is imported THEN the
                notice names each import it replaced, `<label> imported, replacing <label>
                (<file>).`, several joined by ` and `; WHEN a file named like a
                built-in is imported THEN it is refused naming the built-in; WHEN the imported
                row's × is clicked and the confirmation accepted THEN its copy is deleted, its
                row gone, and the ruleset is the first built-in; GIVEN no data folder WHEN a
                clean file is imported THEN it is refused, saying there is no data folder to
                keep its copy in, and the ruleset is unchanged; GIVEN no save open THEN the
                dropdown stands there all the same, on the ruleset in use
SE-GUI-41  GIVEN the PES 17 save open under the official ruleset
           WHEN the Savefile menu's Multi-team AATF… is used
           THEN a dialog titled `Multi-team AATF (<ruleset>)` holds on one row the range's two
                combo boxes, the save's first team picked in both, and lists, under `N teams
                checked, M with issues`, every team under its id and name, its players' rows
                as Live AATF's dock words them and no suggestion, `All clean` under a team
                with none; WHEN the range is narrowed to one team THEN that team alone is
                listed; WHEN Copy to clipboard is clicked THEN the clipboard holds the list as
                plain text, its first line the ruleset, the range and the counts, then the
                team's id and name after a `>`, its `Team-wide issues` line first, then each
                player's line (or `All clean`), indented two spaces, and each row's severity,
                rule and sentence four, and the notice reads `Results of N teams copied.`;
                WHEN the first
                end is moved past the last THEN the last end follows it, and the last end's
                list starts at the first end's team; WHEN an end changes THEN the list is
                checked again only once the ends have rested 500 ms, dimmed and marked
                checking until then; WHEN another ruleset is picked THEN the old one's rows
                and summary are not drawn and Copy to clipboard is disabled until the new
                one's check returns; GIVEN a PES 21 save whose team 703's record comes before
                702's THEN the list and the range's combos run in id order, 702 above 703
SE-GUI-51  GIVEN DBC6's save (`EDIT00000000_DBC6`) open under DBC7, Multi-team AATF open
           WHEN the range is set to 851 to 897
           THEN the line above the list reads `Medal systems: GGG 4, GGSS 21, GSSSS 20,
                SSSSSS 1 · Height systems: Height 8, Manlet 14, Universal 11, GigaHeight 14`,
                and the copied text's first line is the same; WHEN the range is narrowed to
                857 THEN it reads `Medal systems: GGSS 1 · Height systems: Manlet 1`; WHEN the
                ruleset is the official one THEN the line holds the height systems alone
SE-GUI-52  GIVEN the PES 17 save open on All teams, team 701's (/3/) last player row selected and no
                control holding the keyboard
           WHEN Down is pressed
           THEN team 702's (/a/) row is selected and the detail shows its team view; WHEN Up
                is pressed THEN 701's last player is selected again; GIVEN 701's team row, the
                list's first, selected WHEN Up is pressed THEN nothing moves; GIVEN a player's
                Height field holding the keyboard WHEN Down is pressed THEN the selection
                stays; GIVEN Help just opened WHEN Down is pressed THEN the selection stays, and
                once the list has been clicked, Help still open, it moves; GIVEN Live AATF popped
                out WHEN one of its players' rows is clicked and Down pressed THEN the next
                player is selected; WHEN Down is pressed on a row below the list's view THEN the list
                scrolls so the selected row shows, and no widget holds the keyboard after a
                press that moved the selection; GIVEN All teams's last row selected WHEN Down is
                pressed THEN nothing moves; GIVEN the Bump all stats dialog,
                the unsaved-changes list or team 701's slot popover open, or a pointer button
                held on a row, WHEN Down is pressed THEN the selection stays and the dialog,
                list or popover stays open; WHEN the button is released, or PgDn selects a
                player row from the slot popover, THEN Down walks one row again
SE-GUI-53  GIVEN the PES 17 save open on All teams with team 718's player 05 selected
           WHEN PgDn is pressed
           THEN the next team's row is selected, and each PgDn after it the next one's,
                the last team row stopping it; WHEN PgUp is pressed on a player THEN his own
                team's row is selected, and on a team row the one above it; GIVEN a filter
                several teams match THEN the same; GIVEN team 718 picked and its player 01
                selected WHEN PgDn is pressed four times THEN 08, 15, 22 and 23 are selected,
                the last row stopping it, and PgUp twice then selects 16 and 09
SE-GUI-103 GIVEN the PES 2021 save open on All teams, the list scrolled to its top and the
                first team's row selected
           WHEN PgDn is pressed
           THEN the second team's row stands at the list's top edge, on the frame that
                draws it selected; WHEN PgUp is pressed THEN the first team's row stands
                there again; GIVEN the last team's row selected by PgDn THEN the list is
                scrolled to its end, the row as high as that lets it; GIVEN PgDn held over
                many teams THEN every frame draws the selected row at the list's top edge;
                GIVEN Down pressed on a list's last shown row THEN the frame that draws
                the next row selected shows it whole at the list's bottom edge; GIVEN one
                team picked, its first player selected and the row seven below out of
                sight WHEN PgDn is pressed THEN that row is drawn whole at the list's bottom
                edge, the list scrolled no further
SE-GUI-54  GIVEN a player selected
           WHEN "abc" is typed into his shirt name, and into his team's short name
           THEN the records hold "ABC"
SE-GUI-55  GIVEN a stat at 60 and the Live AATF check on
           WHEN ten wheel notches take it to 70 in one go
           THEN one Undo puts back 60; GIVEN a notch on another stat between two notches
                THEN they are two entries; GIVEN a rating cell focused by Tab WHEN Space is
                pressed THEN the next frame's check reads the new rating with no other key;
                GIVEN a digit typed into the Height field THEN no check starts while the
                field holds the keyboard, and once Escape lets it go the next frame's does
SE-GUI-56  GIVEN player A's row clicked, Ctrl+C pressed, then player B's row selected (by a
           click, or by Down from A's row)
           WHEN Ctrl+V is pressed
           THEN B's record holds what Copy stats from A writes, and one Undo restores B;
                the status bar's notice reads `A's stats copied.` after the copy and `A's
                stats pasted onto B.` after the paste, and likewise a Gameplan's, a preset's
                and a formation's, the formation's naming its preset;
                GIVEN team 701's row copied and team 702's row selected WHEN Ctrl+V is
                pressed THEN 702 holds what a Gameplan-only import of 701's document
                writes; GIVEN preset 1 copied from its selector and preset 2 shown WHEN
                Ctrl+V is pressed THEN preset 2 shows all that preset 1 shows, and likewise a
                formation;
                GIVEN a preset copied WHEN a player row is selected and Ctrl+V pressed
                THEN nothing changes; each Ctrl+C puts on the system clipboard a text whose
                first line names what it copied in the notice's words (`# Unlimited Tool
                Works: <name>'s stats`, `… <team>'s Gameplan`, `… <team>'s preset 2`, `…
                <team>'s preset 2 Kick-off formation`;
                SE-GUI-72 has the rest of the text), the last control pressed
                choosing it, the locked formation selector included, a pointer moved with no
                press not; GIVEN preset 2 pressed on team 701's row, then another team's row
                or a player row selected, then 701's row again THEN Ctrl+C copies 701's
                Gameplan; GIVEN team 705's row, whose bench's last nine hold 255 where the
                game writes its own order, copied and pasted onto itself THEN no undo
                entry is pushed and the save stays clean;
                GIVEN the list's filter box holding the keyboard THEN Ctrl+V and Ctrl+C are
                the field's own: no record is written and the clipboard keeps A's stats;
                GIVEN a label's text selected by a drag WHEN Ctrl+C is pressed THEN the
                clipboard holds that text alone, not the selected row's copy; GIVEN
                player A's row selected THEN the Edit menu reads Undo and Redo, then Copy
                and Paste under a separator, and WHEN its Copy is chosen, then player
                B's row selected and its Paste chosen THEN the clipboard, B's record and
                both notices are as with Ctrl+C and Ctrl+V, Copy's tooltip reading `Copies
                A's stats` and Paste's `Pastes the copied stats onto B`, and with preset 1
                of team /f/ the target `Copies /f/'s preset 1` and `Pastes the copied preset
                onto /f/'s preset 1`; GIVEN a player the export refuses selected THEN the Edit menu's
                Copy is disabled
SE-GUI-72  GIVEN a copy made in one Save editor window (a player's stats, a team's Gameplan, a
                preset or a formation) and a second window with another save open, of the
                same PES version or another
           WHEN the same kind of target is selected there and Ctrl+V is pressed
           THEN the target holds what importing the copied part from a Team TOML file of the
                first save writes, as one undo step; the system clipboard's text after each
                Ctrl+C is a Team TOML document under two comment lines, the first naming what
                was copied and the second its kind; GIVEN another save opened in the same
                window after Ctrl+C WHEN Ctrl+V is pressed THEN the copy is pasted there too;
                GIVEN the copy's text handed back with Windows' line ends (CRLF) WHEN Ctrl+V
                is pressed THEN it writes what the copy as copied writes, its notice the same;
                GIVEN a clipboard holding an image, text that is no such document, or a copy
                of another kind than the target WHEN Ctrl+V is pressed THEN nothing changes
                and no undo entry is pushed; GIVEN a team one of whose players stores a
                playing style outside the version's list WHEN Ctrl+C is pressed on its team
                row, on a preset and on a formation THEN each puts its copy on the clipboard;
                WHEN a PES 21 player's stats are pasted onto a PES 17 player THEN the notice
                reads `<A>'s stats pasted onto <B>; <n> values PES 2017 does not store were
                left out.`, n the number of keys PES 17 lacks, and WHEN a PES 18 Gameplan
                holding an instruction PES 17 lacks is pasted THEN its notice ends `1 value
                was left out or changed to fit PES 2017.`
SE-GUI-57  GIVEN a player's Height field being typed in
           WHEN Up is pressed once
           THEN the value is one more; a drag over the field moves it as before
SE-GUI-58  GIVEN a team's Tactics view
           WHEN the wheel turns one notch over the preset selector on 3, or over the
                formation selector on Out-of-possession
           THEN it shows 1, or Kick-off: one step, round past the end
SE-GUI-59  GIVEN a team's lineup list and a row dragged
           WHEN the drag is held over another starter's row
           THEN that row alone is outlined in the selection colour; released off the
                list, no row is; WHEN a bench row is held over a pitch player THEN that
                player alone carries the selected player's corner brackets, and WHEN it
                moves onto the grass THEN no one does; WHEN a starter's row is held over
                his own marker THEN no one does
SE-GUI-60  GIVEN a PES 19 save under the VGL 27 ruleset and a captain whose cards are under
                his tier's limit, using no COM style or A position past it (the tester's
                VGL27 Friendlies save reproduces it by hand)
           WHEN his Skills panel shows
           THEN the Cards used badge's limit counts the captain's choice card; WHEN a COM
                style past the tier's takes the choice THEN the limit drops by one
SE-GUI-61  GIVEN a player's Stronger foot toggle
           WHEN it draws
           THEN the chosen side's word is in the strong text colour and the other
                side's in the normal text grey
SE-GUI-63  GIVEN the PES 17 save open on team 734 under the official rules, Live AATF on, the
                check returned
           THEN the list opens with `Team 734 <name>`, each player's group's head reads
                `Player <id> - <number> - <name>`, `Player <id>` and the hyphens in the weak
                colour and the number and name in the strong text, a coded name in its codes' colours, and
                `Team-wide issues` is in the strong text; WHEN the dock's Copy to clipboard is
                pressed THEN the system clipboard holds the list as text, its first line naming
                the ruleset, team 734 and its error and warning counts, and a notice says so;
                WHEN Show suggestions is on and it is pressed again THEN the text ends with
                `Suggestions` and their groups, and WHEN it is turned off before the next
                check returns THEN the copied text holds no suggestion; GIVEN Live AATF in its
                window THEN the button stands at the count line's right end; GIVEN a team that
                passes THEN the list reads `All clean`, the button is not greyed out and the
                copied text is the header line and `All clean`; GIVEN Show suggestions off
                THEN no suggestion is drawn, and on THEN the list ends with `Suggestions`,
                then each player's head and his `Unused` rows (73410's `Unused: 4 of 5 non-free
                cards used` first), their rule name in the normal text colour; GIVEN no
                check returned yet THEN the button is not greyed out and the copied text is
                `Checking /lit/…`, and with All teams picked and nothing selected `No team is
                open.`, the notice `Live AATF list copied.`; GIVEN a ruleset whose check fails on team 743 THEN the
                list holds the failure line and no `All clean`, and no line says that the team passes
SE-GUI-64  GIVEN the save open on a team, no drag held
           WHEN the pointer is over a player row's name
           THEN the cursor is the pointing hand; GIVEN a filter typed THEN it is the arrow
                (the mark of a held drag's drop place is SE-GUI-75's)
SE-GUI-65  GIVEN the Tactics view, a Starting eleven row pressed 20 points right of its centre
           WHEN it is dragged
           THEN the dragged row is drawn with that point under the pointer, not its centre
SE-GUI-69  GIVEN a team's player list, row 03 pressed 20 points right of its name's start
           WHEN it is dragged 30 points right and 40 down
           THEN the row's handle, place, position and name are drawn 30 points right and 40
                below where they stood, on top of the list, in the colours the row has at rest
                (selected when it is one of a selected group), and its place in the list is
                blank; GIVEN the wheel turned while it is held, until its row leaves the view
                THEN they stay under the pointer, every other row in view is drawn, and a
                release on a teammate's row moves the player there; GIVEN the wheel turned
                between the press and the move THEN the pressed row is the one that follows
                the pointer; WHEN Esc is pressed while it is held THEN nothing follows the
                pointer and the row stands in its place, no player moved; WHEN it is released
                outside the list THEN nothing follows the pointer from that frame on; GIVEN a
                filter typed THEN a press and the same move draw nothing there
SE-GUI-75  GIVEN a team's player list and row 02 held dragged
           WHEN the pointer is over row 06
           THEN a line 2 points thick in the selection colour is drawn across row 06's lower
                edge, a serif at each end, and no row is outlined; WHEN the pointer is over
                row 01 instead THEN the line is across row 01's upper edge; the list draws
                one line at most, also with the pointer on the edge two rows share, and the
                next row's background, a selected row's or a team row's, covers none of
                it; GIVEN the pointer over his own row or
                another team's row THEN no line is drawn; GIVEN the drag released outside
                the list THEN no line is left; GIVEN row 05 held on the edge it shares with
                row 06 THEN the line is across row 06's lower edge, and WHEN released there
                THEN 05's player stands on place 06 and 06's on place 05
SE-GUI-76  GIVEN SE-AATF-09's save open, Live AATF on, 4cc Spring 26 the active ruleset
           WHEN team 701's row is selected
           THEN the Live AATF list holds a warning reading `Preset 1, Kick-off: illegal
                formation.` and then the LB's name with `is outside the area a starter can be
                moved in`; WHEN the LB is dragged on the Tactics pitch to (12, 10) THEN the
                warning is gone; WHEN DBC7 is picked instead THEN the list holds no such
                warning; GIVEN a PES 21 save with the same set THEN none under any ruleset
SE-GUI-77  GIVEN a save holding, beside the cup's teams, a team with id 300 whose roster
                holds players no cup team has, and a player on no roster at all
           WHEN the save is opened
           THEN the team selector lists the cup's teams and not team 300; under All teams
                the list holds no row of team 300, of its players or of the player on
                no roster; a filter typed as team 300's name, then as one of its
                players' names, lists nothing; Multi-team AATF's range offers no team
                300 and its report has none; Fix database changes nothing of team 300
                or its players; GIVEN a cup player's Height edited and the save
                written THEN team 300's record, its players' records and the
                unrostered player's are byte for byte what the opened save held; WHEN
                Output rosters to TSV runs THEN the sheet has no line of team 300; GIVEN
                a second copy of the save in which team 300's name, one of its players'
                Height and a cup player's Height differ, picked in the comparator THEN
                its rows hold the cup player's Height alone
SE-GUI-78  GIVEN the save open on player A of team 701
           WHEN the Player menu's Copy/swap stats… is clicked
           THEN a window titled Copy/swap stats opens with Source and Destination both on A,
                Copy and Swap disabled and their hover saying the two are the same player,
                the line `Copies height, weight, stats, …` under the grid, wrapped at the
                grid's width when longer and naming the stronger hand only on a PES 2020 or
                2021 save (the earlier games' saves store none), and the view under it still
                takes clicks; WHEN the window is closed and opened again THEN Copy, the
                window's height and the line's are as at its first opening; WHEN the
                Source's player dropdown is set to B and Copy is clicked THEN A holds B's
                field set, the window is still open, as wide as before with Copy where it
                was, and its line reads
                `Copied B's stats to A.`, and one Undo restores A; WHEN player C's row is
                then clicked in the list THEN the Destination is C, and a second Copy writes C without the window reopened;
                WHEN Swap is clicked THEN B and C hold each other's field set as one undo
                step; WHEN a team dropdown is changed THEN its player dropdown shows that
                team's first player; GIVEN a team's page shown WHEN the entry is clicked
                THEN both rows start on the team's first player; WHEN the title bar is
                dragged THEN the window moves and stays where it is dropped; WHEN a row's slot
                becomes empty behind the window THEN Copy and Swap are disabled, their hover saying
                `Pick a player in both rows`; WHEN another save is opened THEN the window closes
SE-GUI-79  GIVEN a save open with an edit made, its file written by nothing else since
           WHEN Ctrl+S is pressed
           THEN the status bar's notice reads `<the save's file name> saved (the replaced
                file is kept once as <file name>.bak)`, in the success colour; WHEN Save
                as… writes a save THEN `<file name> saved`, with the same `.bak` detail
                when it replaced a file; WHEN Output rosters to TSV, a Team TOML export, a
                Texport export and each Generate action each write their file THEN each
                publishes `<file> written` with its detail, and the Comparator's Export
                `<file> written`; none reads `Wrote`, and each is a Success notice;
                WHEN a ruleset is imported THEN the notice reads `<label> imported.`
SE-GUI-80  GIVEN team 718 /f/ selected in the interchange panel
           WHEN Team TOML's export is clicked
           THEN the Save dialog suggests `f.toml`; GIVEN a team named `/きらら/` THEN
                `きらら.toml`; GIVEN a team named `/wh?/` with the short name `WHQ` THEN
                `WHQ.toml`; GIVEN that team with an empty short name THEN `<its id>.toml`
SE-GUI-81  GIVEN a team's Tactics page, a starter's name wider than his badge
           WHEN the formation bar is drawn
           THEN it ends with two checkboxes, Scroll and Portraits, both ticked, each with
                its hover; WHEN Portraits is unticked THEN the pitch draws no portrait,
                each badge and name stands where it stood, the captain's mark stands on
                his badge's top edge at its left end and a Live AATF cross stands on its
                badge, and no undo entry or unsaved mark follows; WHEN a starter is
                selected THEN the corner brackets frame his badge, their upright arms its
                height; GIVEN two starters stacked so the lower one's portrait would
                cover the upper one's badge WHEN that badge is clicked THEN the upper
                starter is selected; WHEN a dragged starter or a bench row is held over
                that badge THEN the drop's brackets frame the badge, and WHEN released
                there THEN it swaps with the upper starter;
                GIVEN the editor restarted THEN Portraits is still unticked
SE-GUI-111 GIVEN a team's Tactics page showing a starter's portrait, then a CPK holding another
                one for him copied into the PES folder's download/ and listed
           WHEN UTW's window comes back into focus, or the Save editor is shown again after
                another tool
           THEN the new portrait replaces the old one, which stays shown until the new one is read
SE-GUI-126 GIVEN the PES 21 save's team 701 (/3/) on Tactics, an outfield starter clicked on the
                pitch
           WHEN Right is pressed three times
           THEN his X is three more, nothing else of the formation changes and his popover stays
                open; WHEN Ctrl+Z is then pressed once THEN he is back where he stood
SE-GUI-125 GIVEN a team's portraits shown on the Tactics pitch
           WHEN a CPK is moved in Explorer over the one of its name in the PES folder's download/
           THEN Windows moves it there: UTW has none of that folder's CPKs open
SE-GUI-82  GIVEN the save open on team 718's player 05
           WHEN the detail is drawn
           THEN its title row starts at the pane's left with a three-way toggle, Stats on,
                then the ID and name, a separator under the row, and no Appearance section
                under the columns; WHEN Appearance is pressed THEN the Appearance screen
                shows, the toggle where it stood, and no undo entry or unsaved mark follows;
                WHEN player 07's row is clicked THEN Appearance still shows, for 07; WHEN
                Gameplan is pressed THEN team 718's row is selected and the team view shows,
                Gameplan on, the Tactics bars' first choices 12 points under its fields' row
                with no separator between them; WHEN Stats is pressed THEN player 07 is selected and the Stats
                screen shows; GIVEN team 701's row selected with none of its players shown
                since the save opened WHEN Appearance is pressed THEN 701's first player is
                selected on the Appearance screen; WHEN the save is opened again THEN Stats
                is on, and Appearance pressed on team 718's row selects its first filled
                slot, not player 07; and no team row reads `[click for gameplan]`
SE-GUI-83  GIVEN a cup save open on All teams
           WHEN the team selector is opened
           THEN its first entry reads `All teams`, the teams scroll in any dropdown list's
                height, and under them and a separator stand four radio buttons inside the
                popup, All ticked, 4cc, VGL, Invitational; WHEN VGL is ticked
                THEN the dropdown stays open and lists `VGL teams` and teams 781 to 850
                alone, the player list holds those teams' rows and players alone, and the
                selection is the list's first player; WHEN 4cc is ticked THEN teams 701 to
                780 are listed under `4cc teams`, Backup 9 (780) among them; GIVEN team 781
                picked WHEN Invitational is ticked THEN the selector reads
                `Invitational teams`; WHEN All is ticked THEN it reads `All teams`; GIVEN
                the editor restarted THEN the category is still ticked (`team_category` in
                the tool's settings); and the Comparator's team filter reads `All teams` and lists
                every cup team whatever the category; GIVEN VGL ticked WHEN the unsaved
                changes list's row of a change to team 701 is clicked THEN All is ticked and
                701's row is selected and shown; the same for a player of 701 and for the
                import window's `Select the team with this file's ID` on a file of 701
SE-GUI-84  GIVEN a PES 2021 save open at the default window, the lock's setting off, a
                player's Appearance screen shown
           WHEN it is drawn
           THEN its groups stand in this order: Full Player Customization with Colors at
                its right; Strip style; Physique with Motion at its right and Edit flags
                under Motion; Presentation, each note at its box's right; each group's title
                stands 6 points above the first row under it, as on the Stats screen; five
                frames in a row draw no toolkit warning over it; the pane has no
                scroll bar; Strip style's fifteen settings stand in the plan's three
                columns by five rows, every field one width; the four colours are
                dropdowns, the gloves' and the spectacles' naming White, Black, Red, Blue,
                Yellow, Green, Pink and Turquoise;
                `Outfielder gloves` is a dropdown of `Off` and `Worn in winter`, and
                picking `Worn in winter` writes what ticking Player gloves wrote; Edit
                flags' six boxes stand three a row over `Copy from ID`; GIVEN the lock's
                setting on THEN the ownership line and the switch stand above Full Player
                Customization and the pane still has no scroll bar
SE-GUI-85  GIVEN a PES 2021 save open at the default window, a player's Stats screen shown,
                the `positions_layout` setting absent
           WHEN it is drawn
           THEN the toggle under Playable positions reads `Pitch`, `Left`, `List`, Pitch
                held; WHEN Left is pressed THEN the five rows' first labels share one left
                x and the block's centre is the panel's (within 1 point); WHEN List is
                pressed THEN the 13 labels stand one a row in the order CF SS LWF RWF AMF
                LMF RMF CMF DMF LB RB CB GK, their lefts equal, each position's ratings at
                its label's right; the pane has no scroll bar in any of the three; in each,
                a rating not chosen draws its letter in the normal text colour, darker than
                a button's; WHEN the editor restarts THEN List is still held; GIVEN the
                DBC7 ruleset WHEN Pitch is pressed THEN the three columns' frames end
                higher than under List, on Ability stats' frame's bottom, 10 points under
                its last number box
SE-GUI-86  GIVEN the save open on team 718 /f/, `formation_pictures_folder` absent, the
                formation bar's Portraits ticked
           WHEN Team, `Save a picture of the formations…` is pressed
           THEN a dialog of that title holds, on one grid, `Folder` with the program's
                folder's `formations` and `Browse…`, `File name` with `f.png`; under
                them `With each preset's settings beside its row` unticked, `Portraits`
                ticked, `Without the pitch's grain (smaller file)` unticked, then Save and
                Cancel; ticking the first leaves the name `f.png`; WHEN Portraits is unticked and Save pressed THEN
                `formations/f.png` is written (the folder created), the notice reads
                `f.png written to <folder>` with Open folder, and the bar's
                `portraits` setting is still on; GIVEN the dialog opened again THEN
                Portraits is ticked and the File name box has the warning fill and the
                hover `Already in the folder: Save replaces it.`; WHEN the name is changed
                to one not in the folder THEN the fill and hover go; WHEN it is changed back
                and Save pressed THEN no question asks and the file is written again; GIVEN
                `f.png` put in the folder while the dialog is open THEN the box gets no fill
                until the folder or the name changes or the dialog opens again; GIVEN the
                grain box and the settings box ticked and the editor restarted THEN the dialog opens with both
                ticked, the name `f.png`
SE-GUI-87  GIVEN the save open, the picture of a team whose every preset draws Kick-off
                alone (Fluid formation off, the other two of Kick-off's shape), and
                of a team with a preset whose Fluid formation is on
           WHEN each is written without the settings
           THEN the first is one column of three pitches, 32 + 96 + 320 points wide and
                32 + 30 + 3 x 384 + 2 x 12 high, with no column heads; the second is
                three columns (32 + 96 + 3 x 320 + 2 x 12 wide), headed `Kick-off`,
                `In-possession`, `Out-of-possession`, 22 points higher; each row is
                labelled `Preset n` with `Fluid On` or `Fluid Off` under it; the title holds
                the team's name in its colour codes' colours, its id and `PES 2021`; a
                fluid-off row whose other two formations differ from Kick-off draws all
                three, the two at 60% opacity over the background; a turf pixel of a cell
                is the view's turf colour at that point, its grain included; GIVEN the
                grain box ticked THEN the turf pixels of one band, away from the lines and
                markers, are one colour, and the file is smaller than the grained one;
                GIVEN the PES 2015 save THEN no row has a Fluid line, and every row draws
                Kick-off alone; GIVEN a fluid-off preset whose other two hold Kick-off's
                spots with two players traded, one spot relabelled from DMF to CMF, THEN
                its row draws Kick-off alone; GIVEN one spot of them moved 3 across and 3
                down THEN still alone, and moved 4 down THEN all three
SE-GUI-88  GIVEN the PES 2021 save, a team whose presets hold an advanced instruction that
                takes a player, with its target set
           WHEN its picture is written with the settings
           THEN it is 12 + 240 points wider and 30 higher than without; beside each row
                stand `Formation settings`, the offensive half then the defensive half,
                then `Advanced instructions` with `Attack 1`, `Attack 2`, `Defence 1`,
                `Defence 2`, each value named as the Tactics editor's control names it
                (`Counter Attack`, at full length); the target stands on a line of its own
                after `↳`; a value wider than the column ends in `…`; under the grid one
                line holds `Automatic settings` and its four pairs; GIVEN the PES 2016 save
                THEN no `Advanced instructions` and three Automatic pairs
SE-GUI-110 GIVEN the PES 2021 save open on a team, the PES folder's `dt11_x64.cpk` holding the
                game's pitch texture
           WHEN the Tactics screen is shown
           THEN once the texture is read the pitch is the game's, with its own lines and none
                painted over them; GIVEN a `download` CPK holding another copy THEN that one is
                drawn; GIVEN no PES folder, a folder without the texture, or a PES 2016 save
                THEN the pitch is the painted one; WHEN the team's picture is written THEN its
                pitches are the game's too; GIVEN the grain box ticked THEN they are painted in
                flat bands; WHEN a range of pictures is written THEN the texture is read once
SE-GUI-89  GIVEN a cup save open
           WHEN Savefile, `Save formation pictures for a range of teams…` is pressed
           THEN its dialog holds `Teams`, a combo with the save's first cup team, `to`, a
                combo with its last and `N teams` at the row's right end, the folder row,
                the three boxes and the file-name line naming the first team's file, the
                settings box ticked when it was ticked in the one-team dialog;
                the right combo lists only the teams from the left one on, and picking a
                left one past it moves the right one to the left's team; the dialog keeps
                its width when the settings box flips, the file-name line naming the same file
                in both states; WHEN Save pictures is pressed on a
                range of three teams THEN it reads `Writing 1 of 3: <name> (<id>)` over a
                progress bar with Stop, then `3 pictures written to:` over a
                line `<folder>`, with Open folder and Close, and the folder holds one PNG per
                team; WHEN Stop is pressed after the first picture THEN it reads `Stopped
                after 1 of 3 pictures, written to:` over `<folder>`, and the folder holds
                that one picture; GIVEN two teams of the range whose names differ in capitals alone
                THEN each one's file is named `<name> (<id>).png`, the file-name line says so when the
                first team is one of them, and a problem report made after the run holds no picture
SE-DIF-07  GIVEN SE-GUI-77's save and its second copy
           WHEN diff is run, and with --json
           THEN the report holds the cup player's Height row and nothing of team 300, of
                its player or of the player on no roster
SE-DIF-08  GIVEN two PES 21 saves in which player 70101's abilities edit flag is clear in the
                first and set in the second, every other byte equal
           WHEN diff is run
           THEN the report's one row is his `Edited abilities`, 0 → 1, the values the save
                stores and not the views' off and on; the exit code is 0
SE-TOML-10 GIVEN SE-GUI-77's save
           WHEN export-toml --all-teams --out-dir is run
           THEN the folder holds one <id>.toml per cup team and no 300.toml; WHEN
                export-toml --team 300 is run THEN team 300's file is written
SE-TOML-11 GIVEN a PES 21 save holding no cup team, every team's id under 701
           WHEN export-toml --all-teams --out-dir is run
           THEN it is refused with `the save holds no cup team (ids 701 to 920)`, exits 2
                and creates no folder
SE-GUI-70  GIVEN a PES 17 save open on a player
           WHEN Abilities shows
           THEN the labels `Tight Possession` and `Aggression` paint the colour the label of
                a card PES 17 lacks paints (`Through Passing`'s), which is not the normal
                text colour, a hover on either shows `PES 20+`, and `Speed`'s label paints
                the normal colour; GIVEN a PES 21 save
                THEN `Tight Possession` and `Aggression` paint the normal text colour
SE-GUI-66  GIVEN the PES 17 save open on a player whose own tier, Regular, allows 3 non-free
               cards, 3 of them ticked
           WHEN Abilities shows
           THEN the Skills header reads `Cards used for` and the chip `Regular: 3 of 3`;
               `Cards used for` and the skills' labels (`Heel Trick`) paint the normal
               text colour, `Stronger foot`'s; WHEN a fourth non-free card is ticked THEN the
               chip reads `Regular: 4 of 3` in the error colour
SE-GUI-62  GIVEN the PES 17 save open on a player, the keyboard moved by Tab to a rating cell
                of his Playable positions and Space pressed on it (the rating stepped)
           WHEN Ctrl+Z is pressed, the cell still holding the keyboard
           THEN the rating is back as it was and Undo is disabled; WHEN Ctrl+Y THEN the
                step is back; GIVEN instead his Name field holding the keyboard after a
                letter typed THEN Ctrl+Z leaves the editor's undo history as it was
SE-GUI-16  GIVEN the save open on a team
           WHEN Team TOML export, then import on another team with only the Stats section
                chosen, runs from the interchange dialog
           THEN the file written equals the CLI's export, and the import changes only the
                gameplay fields (the team's colours, kits and every motion staying the
                target's), with a warning list when a value does not fit the save; GIVEN a PES 19
                save on team 701 (/3/) and team 714's file with a 200-letter team name THEN
                the lib's refusal is drawn under the choices Stats, Aesthetics and Gameplan,
                in the error colour, Apply disabled, until Stats is unticked; GIVEN the
                exported file picked as `CO.TOML` THEN the dialog reads it as a Team TOML; GIVEN a
                file that holds one section alone THEN that section is the only choice offered;
                GIVEN the team's own file THEN Apply is disabled above `The team already holds
                every value of the chosen sections.`; GIVEN on a PES 17 save a PES 19 file holding
                Switch Preset Tactics alone, which no team of PES 17 has, THEN Apply is disabled,
                and a note on that setting stands above the line `The team already holds every
                value it can take from the chosen sections.`, as one on the shirt number 420 of a
                PES 17 file does once Apply and Save have written 255
SE-GUI-104 GIVEN a PES 19 save open on team 701 (/3/) and team 714's (/co/) Team TOML picked in
                the interchange dialog
           WHEN `Select the team with this file's ID (714 /co/)` under the `Import into` line
                is clicked
           THEN team 714's row is selected, the line reads `Import into /co/ (714)` with no
                button, and Apply writes 714, 701 untouched; GIVEN the file's `[team] id`
                set to one the save lacks THEN the button is disabled, its tooltip naming
                the ID; GIVEN a `.4ccs` picked THEN no button
SE-GUI-67  GIVEN a PES 19 save open on team 701 (/3/) and team 714's (/co/) Team TOML picked in
                the interchange dialog
           WHEN team 713 (/cm/) is selected before Apply
           THEN the dialog reads `Import into /cm/ (713)` and Apply writes 713, 701 untouched;
                WHEN instead Aesthetics is unticked and a 701 player renamed THEN Apply writes
                the file's stats and the new name stays; WHEN instead Aesthetics is unticked
                and another save opened THEN the dialog stays open with the file picked, and
                Apply writes it onto the new save; WHEN instead "Aesthetics from exports" is
                turned on THEN Apply writes no aesthetics, and once "Edit aesthetics anyway"
                is on, Apply writes them; WHEN 713's file is picked after the first was
                applied THEN the first's `Applied` line goes, and Apply writes 713's file
                onto 701 and reads `Applied cm.toml. The changes stay unsaved until you
                click Save.`, which no line said before Apply; WHEN instead a section is
                unticked before Apply and ticked after it THEN the `Applied` line goes until it
                is unticked again
SE-GUI-68  GIVEN a PES 17 save open on team 714 (/co/)
           WHEN team 714's Team TOML from a PES 21 save, its preset 1 attacking instructions
                holding Wing-Back, which PES 17 lacks, is picked; then the PES 19 squad file
                `pes19_squad.4ccs`; and, on a PES 21 save's team 701, whose players fill slots
                01 to 23, a file naming players 24 and 25
           THEN the first's notes stand under `Import notes (PES 2021 file onto a PES 2017 save)`,
                each group of players counting as many as the command line's import warns of,
                and hold the line `Preset 1 attacking instructions: Wing-Back`; the second's
                group `Goal celebration 1 motion · 23 players`, opened, lists each player's
                slot, name and value change (`01`, his name, `127 → 122`); the third's notes
                are one group, `Empty roster slot · 2 players`; each group stands
                under its code's heading, the headings but Skipped's naming the save's version,
                coming in the order `Skipped: …`, `Left out: …`, `Turned off: …`, `Shortened to fit …`,
                `Changed to fit …`, whatever order the file gives them, each heading's hover
                the catalog's text for its code; a note wider than the panel wraps, the panel
                keeping its width; GIVEN a PES 19 save
                and a PES 21 file whose player has a custom skin colour and cheek type 6, over
                PES 19's 5 THEN the changed values read as the views spell them, `Custom →
                Light` and `6 → 0`
SE-GUI-17  GIVEN a `.4ccs` or `.4cct` file, or a Texport
           WHEN it is opened through the import dialog
           THEN its sections import as the Team TOML import does, read-only for the legacy
                formats; WHEN Texport export runs on a team of a PES 17-21 save THEN the file
                written is a Texport of the save's version (on PES 17 under the first
                `TEXPORT0000000N` the save's folder lacks) that the import dialog reads back
                to the same team values; GIVEN a PES 15 or 16 save THEN the export is
                disabled, its tooltip `The editor cannot write a PES 2015 or 2016 Texport`;
                GIVEN `pes19_squad.4ccs` (23 player records) picked on a PES 19 team with 22
                rostered players THEN it is refused alone, `pes19_squad.4ccs: 23 players in
                the file, but the selected team has only 22: select a team with at least 23`,
                with no section choice and no Apply
SE-GUI-18  GIVEN an aesthetics patch of the save's version
           WHEN Apply aesthetics patch is used
           THEN the preview lists every player it changes with old and new values, Apply is
                one undoable edit, and a patch of another version is refused with the save
                untouched, its sentence (`<path>: the patch is for PES 2021, the save is PES
                2017`) in the error colour; GIVEN the patch also naming team 999 (/zz/), which
                the save lacks, THEN `Team 999 /zz/ is not in this save: its players are
                skipped.` stands in the warning colour above the rest's preview; GIVEN a team of the
                save with none of the players that the patch names for it THEN the summary leaves the
                team out, and each of those players has his line; GIVEN a file
                that cannot be read, or is not TOML, THEN its path and the reader's or the
                parser's error are drawn, no Apply, the save untouched; WHEN a row's item is
                clicked THEN that row's player is selected (71405's row: 71405, not 71403)
                and the selector moves to his team; WHEN another save is opened, or an edit
                gives a player the patch's value, THEN the preview follows it; WHEN an edit
                follows Apply THEN the `Applied` line gives way to the preview (`The save
                already holds every value this patch writes.`); GIVEN an edit still in flight,
                the pointer held, THEN the preview drawn stays, and Apply recomputes it first,
                the edit kept and the patch's values on it; GIVEN a patch of 50 teams, 10 of
                them missing from the save, in the shortest window THEN `Open patch…` and
                `Apply` are in view; GIVEN a warning wider than the panel THEN it wraps inside it, and
                WHEN Apply is clicked THEN the `Applied` line is in view under the list; GIVEN the panel
                closed and its patch written anew WHEN the panel is opened again, from the menu or
                from the ownership line THEN it lists what the new patch changes
SE-GUI-19  GIVEN a player with name color codes
           WHEN settings.toml generation runs on his folder from the view
           THEN the file holds the explicit name string with its codes (never `name = true`,
                the Export upgrader's folder-matching rule)
SE-GUI-33  GIVEN a player whose record has hair length 5 and iris 7
           WHEN settings.toml generation, then Generate in-game face, run on his folder from
                the view
           THEN settings.toml holds no face, hair or iris key, and ingame_face.toml holds
                iris_color = "blue", [hair] length = 5 and every other key the save's version holds;
           GIVEN the PES 16 save's player 73105, whose goal_celebration_2 is 183, past every
                range, WHEN Generate in-game face, then Generate settings.toml THEN
                ingame_face.toml is written, his record's, and the settings.toml dialog shows
                `appearance.motion.goal_celebration_2: 183 is outside 0 to 162` with Write
                disabled; GIVEN him with that value valid and a lip size stored 15, past -7
                to 7, the other way round, the in-game face dialog showing
                `face.lip_size: 8 is outside -7 to 7`; GIVEN no folder chosen, or one that is not
                there, THEN Write is disabled, its tooltip `Choose a folder first` or `This folder
                does not exist`; GIVEN a write that fails THEN the
                dialog stays open with the reason and no notice is shown; WHEN another folder
                is then chosen THEN the reason goes
SE-GUI-34  manual  GIVEN a PES 19 player whose record has a non-default in-game face (long red
                         hair, green iris, a slider moved), his settings.toml and
                         ingame_face.toml the view generated from it, then his record changed
                         to another non-default look (short blond hair, blue iris), the
                         folder compiled and its patch applied to the save
                   WHEN he is opened in PES 19's Edit mode
                   THEN he has the generated look (long red hair, green iris), neither the
                        changed record's nor the default face
SE-GUI-20  withdrawn: no save is stripped, so no Strip again window opens (step 8.36b)
SE-GUI-21  manual  GIVEN the game's own save open while its game runs, a player renamed in its Edit
                        mode and Edit mode left, and another player's stats changed in this editor
                   WHEN Save is clicked
                   THEN a dialog naming the game says to leave Edit mode first, its buttons
                        Reload and Save and Cancel; Cancel leaves the file unchanged; Reload and
                        Save writes a file holding both changes, which shows in game without a
                        restart once Edit mode is opened; GIVEN one field changed both in game
                        and here THEN the file holds this editor's value; GIVEN two players
                        selected together and the game trading one of them to another team while
                        the dialog waits THEN after Reload and Save the next edit through the
                        selection reaches the players their slots now hold
SE-GUI-117 GIVEN a save open with one player's height changed and no game running, and the boots
                 of that player and of another written into the file by a compile
           WHEN Ctrl+S is pressed
           THEN the file holds both boots and the height, the view shows them, and the notice
                says the file was read again; WHEN the height is changed again and Ctrl+S
                pressed THEN the notice is a plain Save's; WHEN another compile writes boots and
                Ctrl+S is pressed with nothing changed here THEN the file keeps them; WHEN Save as…
                is used instead THEN the open file, picked again, keeps the compile's boots, and
                another file is replaced whole; GIVEN the file deleted instead THEN Save writes it
                anew; GIVEN the game's own save, written by the game since it was
                opened here, WHEN Save is clicked while the game runs THEN SE-GUI-21's question
                shows and nothing is written
SE-GUI-22  GIVEN the save open with "Aesthetics from exports" on and "Edit aesthetics
                anyway" off (every start of the tool)
           WHEN the Appearance section (open), the team operations menu, the Savefile menu
                and the import dialog are drawn
           THEN the FPC toggle and the team-wide FPC switch, the boots and gloves assignment,
                Clear visual flags, Fix database and the imports' aesthetics section
                are disabled, each with the ownership line as its tooltip, while Apply
                aesthetics patch is enabled; WHEN the ownership line's link is clicked, on a
                PES 17 save too, THEN the patch panel opens
SE-GUI-23  GIVEN the save open on a team and the aesthetics editable (the setting off, or on
                with "Edit aesthetics anyway" switched on)
           WHEN a team operation runs from its menu (Set edited flag, Set boots and gloves for
                everyone in incremental mode, Set player names to positions, Clear visual flags,
                the last also by Ctrl+F)
           THEN every player of the team carries the operation's values, as one undoable edit,
                and the saved file holds them; WHEN an ID is typed in the boots and gloves
                dialog, or stepped by an arrow key or the wheel, THEN the option it stands beside
                is picked
SE-GUI-35  GIVEN the save open with "Aesthetics from exports" off (the default)
           WHEN the Appearance section (open), the team operations menu, the Savefile menu
                and the import dialog are drawn
           THEN no ownership line and no "Edit aesthetics anyway" switch are drawn, every
                path SE-GUI-22 names is enabled, and an Appearance edit lands in the record
                as an ability edit does; GIVEN the setting switched on in the settings menu
                THEN the next frame draws the switch, off, and the paths disabled
SE-GUI-24  GIVEN the save open on a player
           WHEN Set all stats to N, Bump all stats by N, or Copy or Swap in the Copy/swap
                stats window runs from the player operations
           THEN his ability values are the operation's result (Set and Bump kept within 40 to
                99, weak foot, form and injury untouched; Copy and Swap over the parity row's
                field set, positions, skills and COM styles included), as one undoable edit,
                and the saved file holds them; WHEN Bump all stats is opened again THEN its
                field holds the last N used
SE-GUI-25  GIVEN the team view's Tactics on preset 1
           WHEN the preset bar's Copy/swap, which lists Copy to 2, Copy to 3, Swap with 2 and
                Swap with 3, runs Copy to 2, then the formation bar's, on Kick-off, runs Swap
                with In-possession
           THEN preset 2 shows all that preset 1 showed before the swap, the two formations are
                exchanged, each as one undoable edit
SE-GUI-90  GIVEN SE-GUI-26's three discovered saves, a PES 21 save in another folder opened in
                 an earlier run (the `recent_files` setting), and no save open
           WHEN the view is drawn
           THEN the welcome panel in the middle of the view, titled "Save editor", lists the
                three saves by version, the first PES 21 one with Ctrl+1 beside it and the PES
                19 one with Ctrl+9, under Open… with Ctrl+O and the heading Open from
                Documents, then under the heading Recent files the save opened in an earlier
                run, labelled `[PES 2021] <its folder>\<its file name>`; each heading's text
                starts where the entries' text does; no modal layer is up; WHEN the PES 19
                entry is clicked THEN that save opens and the panel is gone; GIVEN no save
                discovered and none opened THEN the panel reads "No PES saves were found in
                Documents." under Open from Documents; GIVEN the earlier run's save deleted
                THEN no Recent files heading
SE-GUI-91  GIVEN the PES 2021 save on /gd/ (722), its player 10 selected (LB; 12 and 17 share
                 his ability stats and cards as RBs, 13 his ability stats alone, 19 all
                 three)
           WHEN Select all similar players is clicked
           THEN its window shows Position, Cards and Stats ticked and /gd/ chosen, its button
                `Select 2 players`; WHEN Position is unticked THEN `Select 4 players`; WHEN
                Cards is unticked too THEN `Select 5 players`; WHEN Every team is chosen THEN
                the count adds every other team's player with his ability stats; WHEN the
                three are ticked again on /gd/ and Select is clicked THEN rows 10 and 19 are
                filled and the view is titled `2 players`, and the list has not moved; WHEN
                row 10 is clicked, the window opened again, Every team chosen and Select
                clicked THEN the selector reads All teams and the list has scrolled just far
                enough to show row 10, which stands at the list's bottom edge; GIVEN the Team
                selector on /3/ and `72210` typed in the filter WHEN row 10 is clicked, the window
                opened and Select clicked with /gd/ chosen THEN the selector reads /gd/, the filter
                is empty and rows 10 and 19 are both in the list; GIVEN the start of player 10's name
                typed in the filter WHEN Select is clicked with /gd/ chosen THEN the filter is
                empty, and the selector and the category stay as they are
SE-GUI-92  GIVEN /gd/'s players 10, 12, 17 and 19 selected together
           WHEN the view is drawn
           THEN it is titled `4 players`, the toggle's Appearance disabled; Height reads 175
                and Speed 82, both editable; the Name and Shirt name boxes are empty and
                locked; the Registered position combo, the Stronger foot toggle and the LB
                and RB ratings show no choice and stay enabled; no position cell is marked
                registered; no AATF mark and no Cards used badge are drawn; a skill or COM
                playing style only some of the four hold shows its checkbox's mixed mark and
                stays enabled, while one all four hold is ticked; WHEN such a card is clicked
                THEN none of the four holds it, and the next click gives it to every one,
                each one Undo; WHEN Speed is set
                to 85 THEN all four read 85, the unsaved changes list shows four Speed rows,
                and one Undo puts all four back to 82, the four still selected; WHEN the
                Stronger foot's Left is clicked, then LB's label THEN all four are
                left-footed and registered LB, and two Undos put each one's own back;
                GIVEN player 19's nation changed first, WHEN the four are selected THEN
                Nation shows no choice and stays enabled, and a nation picked in its list is
                all four's, one Undo putting each one's own back; GIVEN player 19's Height
                changed to 181 first, WHEN the four are selected THEN Height is empty and
                locked, and WHEN that change is undone THEN Height reads 175 again,
                editable; GIVEN 10, 12 and 17 selected, WHEN 19's row (Height 181) is
                Ctrl+clicked THEN Height is empty and locked in that click's own frame;
                GIVEN the four differing on the stronger hand alone, WHEN they are selected
                THEN the Stronger hand toggle shows no choice and stays enabled while every
                other field shows the first one's value; WHEN Make Gold is pointed
                at THEN its hover reads `Give the 4 players the Gold tier's values from the
                AATF rules in use`, and WHEN it is clicked THEN each of the four holds the Gold
                tier's values for his own data, one Undo putting all four back; GIVEN an
                imported rules file whose Silver tier fails for player 12, WHEN Make Silver
                is clicked THEN none of the four changes, Undo has nothing to undo, and the
                `Cannot apply the tier` dialog shows the error, its message starting with
                player 12's name and /gd/; WHEN Set stats is clicked
                with 70 beside it THEN every ability stat of the four reads 70, one Undo;
                WHEN the Player menu's Set all stats opens THEN its line reads `Set all of
                the 4 players' ability stats to`, and its Set sets the four, one Undo; WHEN
                Bump all stats' Add button adds 2 THEN each one's stats are his own plus 2,
                one Undo (neither dialog has an OK);
                WHEN the Edit menu is opened over a stats copy THEN Paste's hover reads
                `Pastes the copied stats onto 4 players`; WHEN Ctrl+V pastes a stats copy
                THEN all four hold the copied stats, the notice ending `pasted onto 4
                players.`, one Undo; WHEN Ctrl+C is pressed THEN nothing is copied, and the Edit
                menu's Copy is disabled, its hover saying to select one row
SE-GUI-93  GIVEN /gd/'s player 10 selected
           WHEN player 12's row is Ctrl+clicked
           THEN rows 10 and 12 are filled and the view is titled `2 players`; WHEN row 10 is
                Ctrl+clicked THEN player 12 alone is selected, his own view shown; WHEN row 13
                is Ctrl+clicked and then row 19 clicked THEN player 19 alone is selected; WHEN
                Select all similar players is hovered with 12 and 13 selected THEN it is
                disabled, its tooltip "Select one player first"
SE-GUI-94  GIVEN the save open on All teams, /gd/'s player 72205 selected on his Stats screen
           WHEN the screen toggle's Squad is clicked
           THEN the player list is gone; the Team selector stands on the toggle's row, reads
                /gd/ and lists no All teams; the table shows /gd/'s 23 players in roster
                order; the toggle's four buttons stand where they stood on Stats; WHEN /f/ is
                picked in the selector and Stats is clicked THEN the selector reads All teams;
                GIVEN 72205 selected again, WHEN Squad and then Gameplan is clicked THEN
                Gameplan shows /gd/'s screen, /gd/'s row selected; WHEN Squad and then
                Appearance is clicked THEN Appearance shows 72205's; GIVEN the selector on /e/ instead, its player 71701 selected, WHEN Squad is
                clicked, /f/ picked and Stats clicked THEN the selector reads /f/
SE-GUI-95  GIVEN the save open on /gd/, the official ruleset picked
           WHEN Squad is drawn
           THEN the slot, the name and Pos (the registered position) stand left of the group headings General info,
                Main stats, Playable positions, Ability stats, Skills, Tricks and COM playing
                styles, in that order; Scissors Feint is a column of Tricks, not of Skills; Ability
                stats has a Tight Possession and an Aggression column and Main stats a
                Stronger hand column; the Speed heading reads upwards and CB's across; WHEN
                the pointer rests on the Speed heading THEN its tooltip `Speed` shows at once,
                with no hover delay, and on CB's `Centre Back`; 72203's row reads his own
                values in the columns' order, Form, Injury Resistance and the weak foot's two
                as the game numbers them, and the Captain radio is on in the captain's row
                alone; WHEN the table is scrolled to its right
                and bottom ends THEN the slot, name and Pos columns and both heading rows are
                drawn where they were, and the headings' row stays as tall as the tallest
                upward heading of the whole table, whichever part is in view; at every frame
                of a scroll a heading keeps its place over its column's cells; the names
                stand at the Name column's left padding, one wider than the cell cut at its
                right padding, with the room it has in the player list; WHEN another team is
                picked THEN no column changes its width, Playing style's having room for the
                longest name of any version; Weak Foot Accuracy's column, its heading upwards, is as narrow
                as its values with their padding, not as wide as its heading across; the
                groups' edges and the frozen columns' right edge end at the last row's bottom
                when the rows end above the view's; GIVEN the PES 15 save instead THEN there
                is no Tight Possession, Aggression, Physical Contact, Clearing, Reflexes,
                Coverage or Stronger hand column; GIVEN a window wider and taller than the
                default THEN the table's left and right edges each move out by half the
                extra width and its bottom down by the extra height, while the Team selector
                and the toggle stay where they stand at the default size; at either size the
                table's right edge stands 14 points before the window's, where the other
                screens' frames end
SE-GUI-96  GIVEN Squad on /gd/, the official ruleset picked, player 72203 holding Heading and
                 Scissors Feint and 72207 Heading alone
           WHEN the Show row's Ability stats is unticked
           THEN the Ability stats heading and its columns are gone; WHEN None is clicked THEN
                only the slot, name and Pos columns are left; WHEN All is clicked THEN every
                group is shown; WHEN the Cards
                toggle is set to Owned THEN the Skills, Tricks and COM playing styles
                columns give way to two Cards held columns, 72203's row reading Heading then
                Scissors Feint, 72207's Heading in the first, every other row empty; WHEN it
                is set to Short THEN 72203's row reads Heading then Scissors, and hovering
                Scissors shows Scissors Feint under the pointer; after each of these clicks the first
                row's top stands where it did; WHEN a
                held card is clicked and Space pressed THEN nothing changes; WHEN the view is
                built again from the tool's settings THEN the toggle still reads Short; GIVEN
                72203 holding only Heading and the COM playing style Trickster, and the toggle
                on Owned, WHEN Skills is unticked THEN his row reads Trickster alone; GIVEN the
                dbc7 ruleset, which sets no cards apart, THEN the Show row has no Tricks and
                no Free cards box; GIVEN a window wider than the default THEN the Show row
                ends where the line under the title does, and the table starts below it
SE-GUI-127 GIVEN Squad on /gd/ in a window high enough for all 23 rows
           WHEN the wheel is turned down over the table
           THEN the columns scroll to the left under the frozen ones and no row moves; GIVEN a
                lower window, in which some rows are out of view THEN the rows scroll and no
                column moves
SE-GUI-97  GIVEN Squad on /gd/, 72210's Speed set to 90 and 72204's to 70
           WHEN the Speed heading is clicked
           THEN 72210's row is first and 72204's last, the 21 others between them in roster
                order, the heading's triangle pointing down and the column lighter than its
                neighbours; WHEN it is clicked again THEN 72204's row is first, 72210's last,
                the triangle pointing up; WHEN it is clicked a third time THEN the rows are in
                roster order and no triangle is drawn; and the session's roster order is
                unchanged and no unsaved change is listed; GIVEN 72210's Speed the active cell
                WHEN the table is sorted by Speed THEN his Speed is still the active cell; GIVEN
                72210's Weight 100 and the others' 99 WHEN the Weight heading is clicked THEN
                72210's row is first; GIVEN 72210 a GK, 72204 a CB and 72203 an AMF WHEN the
                table is sorted by Pos, smallest first, THEN their rows stand in that order;
                WHEN any other heading is clicked THEN the table is sorted by its own column,
                the ability stat Heading's and the card Heading's included; WHEN the pointer rests
                on # or Name THEN the heading keeps its colour, and a click there sorts nothing; GIVEN the table
                sorted by Stronger hand WHEN a PES 15 save, which has no such column, is opened
                and Squad clicked THEN the rows are in roster order and no triangle is drawn;
                GIVEN SE-GUI-96's held cards and the Cards toggle on Owned WHEN
                the first Cards held heading is clicked THEN 72203's row is first and 72207's
                second
SE-GUI-98  GIVEN Squad on /gd/
           WHEN 72202's GK rating is clicked, 72203's Offensive Awareness Shift+clicked, 88
                typed and Enter pressed
           THEN the three players' Offensive Awareness read 88 and every rating in the block C,
                the unsaved changes list shows three rows, and one Undo puts all three back to
                77; WHEN the same block gets A typed and Enter THEN every rating in the block
                reads A and the Offensive Awareness cells keep their values; WHEN 99 is typed
                and Escape pressed, or 120 typed and Enter pressed over the same block, THEN
                nothing changes; WHEN 72205's Speed is clicked, 66 typed and Down pressed THEN 72205's
                Speed reads 66 and 72206's Speed is the active cell
SE-GUI-99  GIVEN Squad on /gd/, 72201 the captain, 72203 holding Heading
           WHEN 72201's Heading cell is clicked, 72203's Shift+clicked and Space pressed
           THEN neither holds Heading; WHEN Space is pressed again THEN both hold it, each
                press one undo step; WHEN 72201's Heading box is clicked THEN none of 72201,
                72202 and 72203 holds it, as one undo step, and their three cells stay
                selected; WHEN 72205's Captain cell is clicked THEN its radio is
                filled and 72201's empty, the team's captain is roster slot 4 (counting from
                0), and one Undo makes 72201 the captain again
SE-GUI-100 GIVEN Squad on /gd/
           WHEN 72202's Pos cell is clicked, 72203's Shift+clicked and Enter pressed
           THEN a list of the 13 positions opens at 72203's cell; WHEN LB is picked THEN the
                three Pos cells read LB, as one undo step; WHEN 72204's Playing style cell is
                double-clicked THEN its list of playing styles opens there
SE-GUI-101 GIVEN Squad on /gd/, the official ruleset picked, Live AATF on and its first check
                 returned (every /gd/ player is registered CB with no position rated A)
           WHEN the table is drawn
           THEN each of the 23 Pos cells carries the error's mark behind its value, its
                tooltip naming Registered position; the names of the eleven starters, 72201 to
                72211, carry the error's mark at the cell's right end, for Fielded position,
                which no column shows, and the other twelve names none; the dock lists the
                team-wide issues (Tier count, Height quota, Goalkeepers) first and no cell
                carries them; every column is as wide, and every row as tall, as with Live
                AATF off; WHEN 72215's CB rating is set to A and the check returns THEN his Pos
                cell carries no mark
SE-GUI-108 GIVEN Squad on /gd/, 72203 holding Heading
           WHEN 72203's Offensive Awareness is clicked, then 72206's and 72210's names
                Ctrl+clicked
           THEN those three rows' number and name are filled and no other row's, and their
                Offensive Awareness cells are the selected ones, 72210's the active one; WHEN 88
                is typed and Enter pressed THEN the three read 88 and 72204's and 72205's still
                77, one Undo putting the three back to 77, and the three stay selected; WHEN Up
                is pressed THEN 72209's Offensive Awareness alone is selected; GIVEN 72203's
                Offensive Awareness clicked, WHEN 72206's Speed and then 72201's Heading (the ability) are
                Ctrl+clicked THEN those three cells are the selected ones and no other, 72201's
                Heading the active one, and WHEN 72206's Speed is Ctrl+clicked again THEN it is
                no longer selected and 72206's row not filled; GIVEN 72203's, 72206's and
                72210's Heading cells selected apart, WHEN 72210's Heading box is clicked THEN
                all three hold Heading, one Undo putting each one's own back; WHEN 72215's Speed
                is clicked THEN no row is filled and 72215's Speed alone is selected; GIVEN the
                save on All teams, /gd/'s 72210 and 72212 and /e/'s 71701 selected together on
                Stats, WHEN Squad is clicked THEN the selector reads /gd/, 72210's and 72212's
                rows are filled and the active cell is on 72210's row; WHEN Stats is clicked
                THEN the selector reads All teams and the view is titled `2 players`; GIVEN
                72203's Speed the active cell, WHEN 72206's number is clicked THEN 72206 is
                selected and his Speed is the active cell, and WHEN his Pos is clicked THEN his
                Pos is; GIVEN 72203's, 72206's and 72210's Offensive Awareness selected, 72210's
                the active cell, WHEN Shift+Right is pressed THEN 72210's cell in the next column
                is selected too, 72203's and 72206's Offensive Awareness stay selected, and their
                cells in the next column do not; GIVEN 72203's Age clicked WHEN the pointer is
                dragged with Ctrl held from 72206's Age to 72208's Nation THEN 72203's Age and the block from 72206's Age to 72208's Nation
                are selected, and WHEN the pointer is then dragged without Ctrl from 72204's Age
                to 72205's Age THEN those two alone are selected
SE-GUI-114 GIVEN Squad on /gd/
           WHEN an arrow is pressed at the table's edge with a block or cells selected apart
                THEN the selection shrinks to the active cell and the cells apart end, Up on
                the first row and Right on the last column alike; WHEN Shift+Up is pressed
                with cells apart THEN the block takes in the row above and the cells apart
                stay, and a plain Up then ends them; WHEN a block is dragged and a cell
                Ctrl+clicked after it THEN the clicked cell is active and the block's cells
                stay selected apart; WHEN a cell is Shift+clicked with cells apart THEN they
                stay selected and the clicked cell is selected with them; WHEN text is typed
                and Enter pressed with cells apart in different columns THEN each takes the
                text in its own column and each row's other column keeps its value; WHEN a
                third cell, on a row already holding one, is Ctrl+clicked and a value entered
                THEN all three take it, and one Undo takes all three back
SE-GUI-115 GIVEN Squad on /gd/, 72203's Finishing alone set to 88 and its cell clicked
           WHEN Ctrl+C is pressed
           THEN the system clipboard holds `88` alone and a notice says that his Finishing was
                copied; WHEN 72205's Finishing is clicked, 72207's Speed and 72208's CB rating
                Ctrl+clicked and Ctrl+V pressed THEN the two stats read 88, the rating keeps
                its letter, the notice reads `88 pasted into 2 cells.` and one Undo takes both
                back; WHEN Ctrl+V is pressed twice THEN the second paste gives the same notice
                and no undo step; WHEN the text handed back is `88` and a line end THEN it is
                pasted as `88`; WHEN it is a player's stats copied on the Stats screen, or
                `120`, THEN nothing changes and no notice shows; GIVEN 72203 holding Heading, his
                Heading cell clicked and copied THEN the text is `1`, and pasted onto 72204's
                Heading it gives him the card; GIVEN the Cards toggle on Short THEN a card's
                cell copies its short name, a paste onto it changes nothing, and an empty cell
                copies nothing, the Edit menu's Copy dead on it (`The active cell is empty`);
                GIVEN 72203's Finishing clicked THEN the Edit menu's Copy and Paste do what the
                two keys do, Copy's tooltip naming his Finishing and Paste's reading `Pastes
                into the selected cell`, or `cells` with two selected; GIVEN the empty space
                clicked THEN Ctrl+C and Ctrl+V do nothing and both entries are dead, their
                tooltips reading `No cell is selected`
SE-GUI-116 GIVEN Squad on /gd/, 72206's Finishing 80, 72203's 75 and 72209's 70, more than any
                other's but 72210's, the table sorted by Finishing and the three cells selected
                as a block from 72206's to 72209's
           WHEN 60 is pasted
           THEN the three read 60 and 72209's cell alone is selected, so a second paste reaches
                him alone; GIVEN his 61 and a block from his Speed to 72203's, in the row
                below, WHEN an undo gives him 60 again, which puts 72206 between the two, THEN
                72203's Speed alone is selected; GIVEN 72203's Finishing 80, 72207's 76, 72205's
                75 and 72209's 70 selected as a block WHEN 90 is pasted, which changes the order
                of the two in the middle, THEN the block stays and a second paste reaches the
                same four
SE-GUI-109 GIVEN Squad on /gd/ in roster order, 72203's Finishing clicked
           WHEN Down is pressed
           THEN 72204's Finishing is the active cell and 72204 the selected player; WHEN Right
                and Tab are pressed, then Left and Shift+Tab, THEN the active cell moves two
                columns right and comes back; WHEN Shift+Down is pressed twice and Shift+Right
                once THEN the selected cells are 72204's, 72205's and 72206's in those two
                columns; WHEN Up is pressed THEN 72205's cell alone is selected; WHEN 72208's
                Finishing is clicked and 72210's Shift+clicked, or the pointer dragged from the
                one to the other, THEN the Finishing cells of 72208, 72209 and 72210 are
                selected; WHEN the Finishing heading is clicked THEN 72210's cell alone is
                selected; WHEN PageDown is pressed THEN another player is selected and the
                active cell is in his row; GIVEN 72203's Finishing clicked and 72206's and
                72210's names Ctrl+clicked, WHEN the table's horizontal scroll bar is pressed
                THEN the three rows stay filled; WHEN 88 is typed and the empty space below the
                rows clicked THEN the three Finishing cells read 88, no cell is drawn selected or
                active, no row is filled and 72210 is the selected player; WHEN 99 is typed,
                or Enter or Shift+Enter pressed, THEN nothing changes; WHEN Down is pressed THEN
                72210's Finishing is the active cell again, alone selected; GIVEN 72203's Heading card clicked and
                the empty space clicked, WHEN Space is pressed THEN his Heading is unchanged,
                and WHEN Tab is pressed THEN his Heading is the active cell again; GIVEN the
                empty space clicked, WHEN Stats and then Squad are clicked THEN the active cell
                is drawn again; GIVEN 72210 moved to another row, his Finishing clicked and the
                empty space clicked, WHEN the move is undone THEN his Finishing is the active
                cell again, on the row he went back to; GIVEN the empty space clicked, WHEN
                72206's Finishing is Ctrl+clicked, or Shift+clicked, THEN it alone is selected;
                GIVEN the empty space clicked, WHEN 72206's Heading box is Ctrl+clicked, or
                Shift+clicked, THEN its cell alone is selected and the card unchanged; GIVEN the
                last row's Pos list open over the empty space, WHEN LB is clicked in it THEN LB is
                written and the Pos cell stays active; GIVEN every group hidden by the Show
                row's None and 72203's Pos clicked, WHEN the space right of Pos is clicked THEN
                no cell is drawn selected
SE-GUI-121 GIVEN Squad on /gd/, 72203 holding Heading, that card's cell clicked beside its box
           WHEN Help is opened, Space pressed and 8 typed
           THEN he still holds Heading, and nothing is typed over the cell; WHEN the same cell is
                clicked, Help still open, and Space pressed THEN he no longer holds it; WHEN Help is
                clicked and Space pressed THEN nothing changes; WHEN Help is closed and Space
                pressed THEN he holds it again; GIVEN 88 copied from a stat's cell and another
                player's active WHEN Help is opened and Ctrl+V pressed THEN nothing changes; WHEN the
                cell is clicked, Help still open, and Ctrl+V pressed THEN it has 88; WHEN a third
                player's cell is clicked, then Help, and Ctrl+V pressed THEN nothing changes; WHEN
                Edit > Paste is picked THEN that cell has 88; GIVEN Live AATF
                popped out and a stat's cell active WHEN one of
                its rows is clicked, 88 typed and Enter pressed THEN that row's player has 88 in
                the active cell's column; GIVEN the Comparator open and a stat's cell active WHEN
                one of its rows is clicked and 8 typed THEN it is typed over the cell; GIVEN
                Copy/swap stats open, a card's cell clicked WHEN its entry is picked in the Player menu
                again and Space pressed THEN nothing changes
SE-GUI-122 GIVEN Squad on /gd/, the list of 72203's Pos cell open
           WHEN Tab, Shift+Tab, Left and Right are pressed in turn
           THEN the keyboard stays on the list's entry, and Enter picks it; GIVEN the list open again
                WHEN the wheel scrolls the table sideways THEN the list stays open, as Pos stays in
                view; WHEN the wheel scrolls its cell out of view THEN the list closes and nothing is
                written; GIVEN 8 typed over 72203's Speed WHEN the wheel scrolls the cell out of
                view THEN it stays out of view until a key changes the text (a digit, Delete,
                Backspace, a cut or a paste), which brings it back with the text as changed
SE-GUI-123 GIVEN a player's shirt number changed, on Gameplan
           WHEN the item of its row in the unsaved changes list is hovered, then clicked
           THEN the pointer is a hand and the tooltip `Click to switch to this player`, and the click
                selects him
SE-GUI-124 GIVEN a rules file with forty errors
           WHEN it is imported
           THEN the errors scroll in their dialog and OK stays on the screen; GIVEN an imported
                ruleset in use whose copy was deleted from the data folder WHEN it is removed with
                its × THEN no refusal is shown and the first built-in ruleset is in use, with no
                notice; GIVEN Live AATF in a window of its own at its first size and /nepgen/
                passing under `Divegrass Before Christmas 7` THEN Copy to clipboard is whole inside
                the window, the line before it is cut with an ellipsis, and a hover shows all of it;
                GIVEN that window dragged to its narrowest WHEN a player is edited THEN the count,
                `checking…` and Copy to clipboard stand side by side; GIVEN the forty errors
                scrolled to the last and OK clicked WHEN the file is imported again with the first of
                them mended THEN the list opens at its first error
SE-GUI-113 GIVEN the PES 17 save open on team 734 under the official rules, on Squad
           WHEN the table is drawn once the players' medal tiers are read
           THEN the Pos cell of each player the rules read as gold, silver or bronze is
                outlined inside its edge in that tier's colour, and no other Pos cell is; WHEN
                the Speed heading is clicked THEN each outline stays on its player's row
SE-GUI-26  GIVEN two PES 21 saves and one PES 19 save under the test's Documents folder, the
                 PES 19 one the newest, no folder remembered from an earlier open, and one of
                 the three opened earlier in the session
           WHEN the File menu is drawn
           THEN it reads Open… with Ctrl+O, Save with Ctrl+S and Save as… with Ctrl+Shift+S,
                the two disabled while no save is open; then, under a separator, the weak
                heading Open from Documents over the three discovered saves, each labelled
                by its version alone, the first PES 21 one with Ctrl+1 beside it and the
                PES 19 one with Ctrl+9; then, under a separator, the weak heading Recent
                files over the recent save, labelled with its version in brackets, its
                folder and its file name (`[PES 2021] <folder>\<file name>`); then, under a
                separator, Close save with Ctrl+W, disabled, and Exit with Ctrl+Q; and no
                other separator; GIVEN no save opened earlier THEN no Recent files heading
                and its separator; GIVEN no save discovered THEN the weak line `No PES saves
                were found in Documents.` stands under its heading; GIVEN two
                recent saves WHEN the older is clicked THEN it opens and stands first under
                Recent files; GIVEN thirteen discovered saves and ten recent ones in a
                1280 × 600 window WHEN the File menu is opened THEN Open…, Close save and Exit
                stand inside the window, and scrolling the menu brings the oldest recent save
                into view while they stay where they are, and in a window the whole menu fits it
                opens with no scroll bar and no shortcut moves as it opens; WHEN the menu is
                closed and Ctrl+9 is pressed
                THEN the PES 19 save opens, and WHEN Ctrl+7 is pressed (no PES 17 save found)
                THEN the file picker opens; WHEN Ctrl+Shift+9 is pressed, or Ctrl+9 while the
                Name field holds the keyboard, THEN nothing opens and no prompt shows; WHEN
                the menu's Open… is used THEN the picker starts in the PES 19 save's
                folder, the newest discovered one's, whatever the selector holds, and with
                no save discovered, in no folder; WHEN a save is then opened from
                `<test folder>/backups` and Open… is used again THEN the picker starts
                in `<test folder>/backups`, and still does after the editor is started again
                from the same settings, and WHEN that folder no longer exists THEN in the
                newest discovered save's again; WHEN Save as… writes a new
                path THEN the file replaced, if any, is kept once as its .bak; with the save's
                own PES running, Save of a save opened from another path, and Save as… to a
                new path outside the game's save folder, write with no question, while the game's own save as the new path gets SE-GUI-21's question
                first, its Reload and Save reading that save and writing it, the opened file
                unchanged; WHEN Ctrl+Shift+S
                is pressed with a save open, the Name field holding the keyboard, THEN the
                Save as… picker opens
SE-GUI-105 GIVEN the PES 2021 save open with one unsaved edit
           WHEN Close save is clicked in the File menu
           THEN the unsaved changes prompt shows; WHEN it discards THEN the welcome panel
                shows and Undo is disabled; GIVEN the save open with no unsaved edit WHEN
                Ctrl+W is pressed THEN the welcome panel shows at once, no prompt; WHEN
                Ctrl+W is pressed while the Name field holds the keyboard THEN the save stays
                open; WHEN Exit is clicked THEN the window's close is requested, as by its
                close button
SE-GUI-106 GIVEN the PES 2021 save open, a player holding nation 135 selected
           WHEN the view is drawn
           THEN the Nation combo reads `135 - USA` on the Name field's span (`135 - UNITED
                STATES` on the PES 2017 save; a held 100, which PES 2021 lacks, reads `100 -
                ?`); WHEN the list is opened THEN it lists the version's nations by ID, the
                held row in view on the first frame it draws; WHEN 231 is typed in the open
                list THEN `231 - SAN MARINO` is picked, its row alone marked, and scrolled into
                view, and one Undo puts 135 back; WHEN `san` is typed instead THEN 231 is picked the same; WHEN `South
                S` is typed THEN 312 is picked; WHEN a pause of over a second parts two digits
                THEN the second starts a new ID, and one Undo after the list closes still puts
                135 back; WHEN `23 1` is typed THEN 231 is picked, a space ignored in an ID;
                WHEN `-ital` is typed THEN 215 is picked, a character that is no letter,
                digit or space ignored; WHEN Down is pressed in the open list, then 231 typed
                and Enter pressed THEN 231 stays picked and the list closes; WHEN 231 is typed
                and Escape pressed, at once, over a second later or after Down, THEN the list
                closes, the player holds 135 and Undo has nothing new to take back
SE-GUI-107 GIVEN SE-TOML-11's save
           WHEN it is opened
           THEN the status bar's warning reads `This save holds no cup team (ids 701 to
                920).`; WHEN the PES 21 fixture save is opened instead THEN no notice shows
SE-GUI-119 GIVEN SE-TOML-11's save open
           WHEN the Savefile menu is opened
           THEN Output rosters to TSV…, Save formation pictures for a range of teams… and
                Multi-team AATF… are gray, `This save holds no cup team (ids 701 to 920).` on
                hover, and the menu's other entries are not; GIVEN the PES 21 fixture save
                open instead THEN none is gray
SE-GUI-27  GIVEN the save open
           WHEN Output rosters to TSV runs
           THEN the file written holds, for every cup team, its name on a line of its own, then one
                tab-separated row per player (number, name, registered position, Finishing as
                the rating, captain mark, height, playing style, skills, COM styles), as
                4ccEditor's output does; WHEN
                Fix database is chosen THEN it runs with no question, as one undo step, and
                the notice names what it changed, each repair that changed a record
                (`Database fixed: base copies repaired, visual and strip flags cleared, kit
                slots reset` on a PES 17 save needing all four; `Database fixed: visual flags
                cleared` on one repaired before and edited since); Ctrl+Z restores every
                record it changed; WHEN it is chosen again
                THEN it changes nothing, adds no undo step, and the notice reads `Database
                already fixed.`; GIVEN a save of any version whose player 70101 has 70102 as
                his base copy, with the base-copy flag off where the record has one (PES 15 to
                18), WHEN the repair runs THEN 70102 is still his base copy
SE-GUI-28  withdrawn: the editor reads the selector for nothing, so no
           version warning shows (0.0.2-sel)
SE-GUI-29  manual  GIVEN a Texport written by SE-GUI-17's export from a PES 17, 18 and 19 save
           WHEN each is imported through the game's own team import, in that version
           THEN the game accepts it and the imported team shows the exported squad and its
                players' names
SE-GUI-118 manual  GIVEN a Texport written by SE-GUI-17's export from a PES 20 and 21 save
           WHEN each is imported through the game's own team import, in that version
           THEN the game accepts it and the imported team shows the exported squad and its
                players' names
SE-GUI-30  GIVEN the PES 17 save open on a team with violations under the active ruleset
           WHEN Live AATF is switched on
           THEN the docked panel reads `Checking <team>…` until the first check returns, then
                lists the team's violations under `N issues · <ruleset>`, its `Team-wide
                issues` group above every player's, a player's row's tooltip `Click to switch
                to this player`, a `FieldedNotA` row's `Click to show him on the team's pitch` and a
                team-wide row's none, and clicking a row
                selects that player (a `FieldedNotA` row his team's row, the named preset
                shown on a formation carrying the cross) and scrolls the player list to the row
                selected, a click on a team-wide row selecting nothing; GIVEN Squad shown and 8 typed over a cell WHEN a `FieldedNotA` row is
                clicked THEN the typed value is written, Gameplan shows his team's pitch, and the
                Team selector reads All teams again if it did before Squad; WHEN an edit fixes one of them THEN the list stays,
                marked `checking…`, until the check returns, its row then gone and N one less,
                and an undo brings it back; WHEN another team is opened, or another ruleset
                picked in the toolbar's dropdown, THEN the list and N are that team's, or that
                ruleset's; the panel checks
                the selected row's team (a player's or a team row's own, another team's
                when the filter lists it), else the selector's (with All teams picked and nothing
                selected: `No team is open.`);
                GIVEN the PES 15 save with a team that passes THEN the header reads `<team>
                passes <ruleset> with no issues.`, and WHEN an edit breaks a rule and the last one is
                fixed THEN it reads so again; WHEN the tool is reopened THEN Live AATF is
                still on
SE-GUI-47  GIVEN the PES 17 save open on team 718 under DBC7, Live AATF on, one bench player's
                Speed raised one past his Regular tier's target, the check returned
           THEN the starting eleven's players with rows stand in the dock's left column and the
                bench player's in its right, each under the line naming him, both columns from
                the same top (718 has no rows of its own under DBC7: where a team has some, they
                stand above both columns at the full width, which `team_widgets`' tests pin)
SE-GUI-48  GIVEN SE-GUI-47's save, team, edit and check, the list in the dock
           WHEN the pop-out icon at the dock header's right end is clicked
           THEN the dock is gone and a window titled `Live AATF` holds the dock's count line
                and the same rows, the players' groups in one column in roster order (the
                bench player 71801's, slot 0, above the starter 71808's, slot 7),
                its dock icon left of its close button, where it stays the frames after a
                touch on the window; WHEN a row of 71801's group is clicked in the window THEN
                71801 (718's slot 0) is selected; WHEN the dock icon is clicked THEN the
                window is gone and the dock is back with its two columns; WHEN the list is
                popped out again and the window's close button clicked THEN Live AATF is off
                (the toolbar's button unfilled, no list, no marks), and WHEN it is turned on
                again THEN the list opens in the window, `live_window` read back from the
                settings
SE-GUI-49  GIVEN SE-GUI-48's save, team, edit and check, the list in the dock
           WHEN the close button right of the dock header's pop-out icon is clicked
           THEN Live AATF is off (the toolbar's button unfilled, no list, no marks), and WHEN
                it is turned on again THEN the list opens in the dock, `live_window` still off;
                the dock's close button is the window's in size and stroke, and stands right of
                the pop-out icon by the window's spacing between its dock icon and close button
SE-GUI-50  GIVEN the PES 17 save open on team 718 in the team view, the sidebar's selector on
                PES 2021 with a folder that passes its check, and the exe check reporting
                that PES 2017's folder does not exist
           WHEN the view is drawn
           THEN a `Set PES path` button stands in the pitch's bottom-right corner, its
                left edge as far from the bottom penalty box's right line as its right edge is
                from the pitch's right edge and its bottom from the pitch's bottom, within half
                a point, its tooltip names PES 2017, and every starter's portrait is the
                placeholder; WHEN the check reports PES 2017's folder holding `PES2017.exe`
                THEN the button is gone and the portraits are read from that folder, not
                from PES 2021's; WHEN it reports `PES2019.exe` there instead THEN it is
                back; WHEN it is clicked and the folder picker returns
                `<test folder>/Pro Evolution Soccer 2017` THEN the common settings'
                `pes_folder_path` reads `<test folder>/Pro Evolution Soccer 20**`, and the
                selector's setting is still PES 2021. Manual: the click opens the native
                folder picker. (The check itself, a folder's listing on a change and on the
                window's focus, is the shell's, ST-SIDE-03.)
SE-GUI-36  GIVEN SE-GUI-30's save and team, Live AATF on and its first check returned, one
                 player of the team breaking the Height rule alone and another breaking none
           WHEN the view is drawn
           THEN the toolbar's Live AATF is a button whose label holds the play sign, the list
                shows a cross beside the first player and a check mark beside the second; WHEN
                the first is selected THEN a cross stands beside the Height box, its tooltip
                the dock's line for that violation, and no other field carries one; WHEN an edit fixes the
                height and the check returns THEN both marks are a check mark and the cross
                beside the box is gone; WHEN Live AATF is switched off THEN no mark is drawn;
                WHEN another ruleset is picked THEN the old ruleset's result marks no row and
                crosses no field, and once the new one's check returns its marks are drawn; GIVEN VTL12
                Friendlies picked and a player without Malicia selected THEN the cross stands beside
                the Free cards header, not beside Skills; GIVEN VGL26 picked, Show suggestions on and a
                player without the Heading card selected THEN the suggestion's mark stands beside the
                Skills header, not beside Tricks
SE-GUI-37  GIVEN the PES 17 save open on team 701
           WHEN the list is drawn
           THEN a team row heads the team's players, naming 701 and the team with its colours
                1-2 as swatches; WHEN it is clicked THEN the detail shows the team view (its
                name, short name, colours, manager and stadium ids, the Kit slots… button, the
                Tactics), and the quick actions and the Player menu's entries are disabled, the
                Make buttons' tooltip "These buttons act on a player: pick a player row";
                WHEN the team's short name is edited THEN the team row carries the unsaved dot
                and none of its players does; WHEN the team row is dragged onto a player row
                THEN nothing moves; WHEN a player row is clicked THEN the player's Stats
                screen shows, its title's row his id then his name, under it General info,
                Skills and Ability stats side by side left to right at the 1280 × 780 window,
                their tops level; and no view draws "Save editor"
SE-GUI-38  GIVEN the save, player 70101's name set to the colour code `\x11cff0000ff` then `AB`,
                and his shirt name to 20 letters, before it is opened
           WHEN he is selected
           THEN the Name label reads "Name (12/61)", its count in the theme's quiet count grey (`#5a5a5a`, a
                disabled card label's, on the dark theme; `#9f9f9f` on the light one), and the Shirt
                name label "Shirt name (20/18)", the shirt field tinted with the warning colour, its count
                in the error colour, and its hover the "PES 2019
                and older show 18 letters" sentence; WHEN a letter is deleted from the shirt
                name THEN it reads "Shirt name (19/18)", still tinted, and a letter typed after it is
                refused; WHEN another is deleted THEN "(18/18)" is in the warning colour and the
                field untinted, and at "(17/18)" the count is in that grey; WHEN 47 bytes are typed as his name THEN "Name (47/61)", tinted, its hover
                the cut PES 2019 makes; GIVEN the PES 16 save THEN a player's Shirt name label's
                limit is 16 and its Name label's 46
SE-GUI-39  GIVEN the PES 21 save with team 718's preset 1, team 722's three presets and team
                701's Kick-off set to the formations of the draft's PES 21 sample save (the
                fixture's teams carry a fresh save's default formations), open on team 718
                (/f/), its Tactics on preset 1, fluid formation on
           WHEN Kick-off, In possession and Out of possession are shown in turn
           THEN the pitch's bottom-left corner reads `3-3-2-2`, `3-3-4` and `3-4-2-1`, as the
                game's formation screen does; WHEN team 722 (/gd/) is shown THEN its presets 1, 2
                and 3 read `4-2-1-3`, `4-3-1-2` and `4-3-2-1`; WHEN team 701 (/3/) is shown THEN
                it reads `3-3-1-3`, and WHEN its AMF's position is changed to CMF THEN `3-4-3`,
                and WHEN he is dragged to another spot instead THEN `3-3-1-3` still
SE-GUI-40  GIVEN the PES 21 save open on a player whose registered position is not SS
           WHEN the SS label of his Playable positions is clicked
           THEN his registered position is SS (Main stats' combo reads it, the SS cell is
                outlined) as one undoable edit, his ratings unchanged; WHEN Undo is invoked
                THEN the earlier position is back
SE-GUI-31  GIVEN the common settings' FPC hide IDs set to 60 (boots) and 12 (gloves), "Edit
                aesthetics anyway" switched on, and the player's Appearance screen open
           WHEN Hide default body is used on a player whose boots and gloves IDs are 0
           THEN his record holds boots 60 and gloves 12 and Appearance reads "The default body is currently hidden";
                WHEN Show default body is used THEN both are 0 again; GIVEN a player whose boots ID is
                55 THEN Appearance reads "The default body is currently shown"; WHEN Ctrl+I, the Player menu's
                FPC entry or the Team menu's Hide default body (Enable FPC) and Show default
                body (Disable FPC) run THEN they write and clear 60 and 12 the same; the
                Player menu's entry reads Hide default body (Enable FPC) on a player whose
                body is shown and Show default body (Disable FPC) on one whose body is
                hidden, and a player holding 55 and 11 keeps them
SE-GUI-32  GIVEN the save open and VTL11 picked in the toolbar's ruleset dropdown (SE-GUI-15)
           WHEN the tool is closed and reopened
           THEN the `aatf_ruleset` setting reads `vtl11`, the tool's other keys unchanged, the
                dropdown shows VTL11's description and the quick actions are VTL11's
                (SE-GUI-09), the settings menu's Save editor section holds no rules file row,
                and `check-aatf` run without `--rules` checks against VTL11; GIVEN the setting
                naming an imported file no longer in the data folder's `rules/` THEN at start
                the ruleset is the first built-in one and a warning notice says so, and no
                quick action, badge or list shows a load error; GIVEN it naming an imported
                file still there (Cup Rules) THEN at start the dropdown shows Cup Rules with
                no notice, and opened it lists the built-ins, then Cup Rules and its remove
                row, then Import rules file…
SE-GUI-44  GIVEN a save open and DBC7, which carries a logo and a page, the active ruleset
           WHEN the view is drawn at the 1280-wide window
           THEN the logo stands 28 points high, its right edge 14 points from the window's
                and its top 8 from the view's, and every other widget stands where it does
                under the same ruleset without a logo; its tooltip reads DBC7's name, a blank line, "Click to
                open the event's page:" and its page, each on its line, and a click
                opens the page; the toolbar's band, the panel's fill with a line under it,
                runs from the view's left edge to 14 points left of the logo, and with Live
                AATF on, Show suggestions shown and unsaved changes the bar's last widget
                ends inside the band; GIVEN a ruleset without a logo THEN nothing is drawn
                there and the band runs to the view's right edge
SE-AATF-08 GIVEN SE-AATF-03's save and the command started from a folder holding no file
                named `vgl27`
           WHEN check-aatf is run with --rules vgl27, then with --rules nosuch, then with
                --rules naming by its path a file called `vgl27` that is SE-AATF-07's
                official ruleset
           THEN the first prints SE-AATF-03's VGL27 violation; the second checks nothing,
                exits 2 and its error names `nosuch` and every embedded ruleset's stem; the
                third checks against the file: the VGL27 violation is not printed
SE-AATF-09 GIVEN a PES 17 save whose team 701 has, in preset 1's Kick-off set, its LB at
                (2, 10), and whose team 702 has the same in preset 1's In-possession set
                with Fluid formation off
           WHEN check-aatf is run with --rules spring26, then with --rules dbc7
           THEN the first prints one warning on team 701 starting `Preset 1, Kick-off: illegal
                formation.` and naming the LB by name, none on team 702 for it, and exits 0
                when no team has an error; the second prints no such warning; GIVEN a PES 19
                save whose team 701 has the same Kick-off set WHEN check-aatf is run with
                --rules spring26 THEN it prints the same warning on team 701
SE-AATF-10 GIVEN SE-GUI-77's save, team 300 holding an error-severity violation and
                the cup's teams none
           WHEN check-aatf is run with no --teams, then with --teams 300
           THEN the first prints nothing of team 300 and exits 0; the second prints
                team 300's violation and exits 1
SE-TL-06   GIVEN SE-TOML-11's save
           WHEN export-teams-list --yes is run
           THEN it is refused with `the save holds no cup team (ids 701 to 920)`, exits 2,
                and teams_list.txt is neither read nor written
SE-AATF-11 GIVEN SE-TOML-11's save
           WHEN check-aatf is run with no --teams, then with --teams 101
           THEN the first is refused with `the save holds no cup team (ids 701 to 920)` and
                exits 2; the second checks team 101 and is not refused
SE-REP-01  GIVEN a repro bundle (`plans/core/architecture.md` "Repro bundles") whose journal
                opens the save, sets player 70101's Height from the value the save holds to
                another and writes the save, the save so written its kept output
           WHEN `save-editor replay` is run on it
           THEN it prints that the write matches and exits 0
SE-REP-02  GIVEN SE-REP-01's bundle with the Height step taken out of its journal
           WHEN `save-editor replay` is run on it
           THEN it prints that the write differs, naming player 70101's Height with the
                replayed value and the written one, and exits 1
SE-REP-03  GIVEN SE-REP-01's bundle with the Height step's old value one above the value the
                save holds
           WHEN `save-editor replay` is run on it
           THEN it stops at that step, printing its line, the value the save holds and the
                one the step expected; it compares no write and exits 1
SE-REP-04  GIVEN SE-REP-01's bundle whose journal writes the save to the same path a second
                time after the Height step, the second write its kept output
           WHEN `save-editor replay` is run on it
           THEN it prints the first write as replaced by a later one and not compared, the
                second as matching, and exits 0
SE-REP-05  GIVEN SE-REP-01's bundle recorded by another Studio version
           WHEN `save-editor replay` is run on it
           THEN it prints both versions, replays the bundle as in SE-REP-01 and exits 0
SE-REP-06  GIVEN a file that is not a zip, then SE-REP-01's bundle with one byte of its kept
                input changed
           WHEN `save-editor replay` is run on each
           THEN each prints why it is not a bundle it can replay (not a zip; the input's
                bytes do not match the journal's SHA-256), replays nothing and exits 2
SE-REP-07  GIVEN SE-REP-01's steps kept as an earlier session (`plans/core/architecture.md`
                "Repro bundles", "Earlier sessions are kept on disk"), its save opened and
                written as decrypted sections and salt, once for a save of each version the
                tests hold
           WHEN `save-editor replay` is run on the bundle holding it
           THEN each save rebuilds to the journal's SHA-256 and the write matches; GIVEN one
                byte of a decrypted section changed THEN it prints that the rebuilt save does
                not match its SHA-256, replays nothing and exits 2
SE-REP-08  GIVEN SE-REP-07's earlier session as the bundle a report keeps under `sessions/`,
                for a save of each version the tests hold, and a folder that does not exist
           WHEN `save-editor unpack-session` is run on the bundle and the folder
           THEN the folder holds `inputs/0-<name>` and `outputs/0-<name>`, `<name>` the
                save's file name, each byte for byte the save the session opened or wrote,
                and it exits 0; GIVEN one byte of a decrypted section
                changed, the folder already holding a file, or a file that is not a zip
                as the bundle, THEN it prints why, writes nothing and exits 2
```

**A folder of Texports on the command line** (`README.md` "CLI")

```
SE-TED-01  GIVEN a PES 2017 and a PES 2021 save, and for each a folder with one Texport of its version beside
                a subfolder with a second one, of two teams whose players and tactics differ from
                the save's
           WHEN import-texports is run on the folder
           THEN --out holds each file's players, tactics and team name on the team the file
                names, every other team is as in --base, a texport_imported line names each team
                with its file, in the order of the team IDs, and the exit code is 0
SE-TED-02  GIVEN SE-TED-01's folders
           WHEN import-texports is run with --gameplan
           THEN the two teams' tactics are the files', and their names, players' values, shirt
                numbers and looks stay those of --base
SE-TED-03  GIVEN a PES 2017 save and a folder with two PES 2017 Texports of different teams, one named
                `notes` and one `TEXPORT00000000 maydave o`, a readme and a save
           WHEN import-texports is run on it
           THEN both Texports are imported, a texport_other_file warning names the readme and
                another the save, and the exit code is 0
SE-TED-04  GIVEN a folder with a good Texport and one bad file at a time: a Texport of a team the save
                lacks; a `.ted` cut short; a zip named `TEXPORT00000006.zip`; and a folder with
                that zip alone
           WHEN import-texports is run on each
           THEN the good Texport, where there is one, is imported, --out is written, an error
                line names the bad file (texport_team_not_in_save with its team,
                texport_not_imported for the `.ted` and the zip), and the exit code is 1
SE-TED-05  GIVEN a folder with two different Texports of one team, each named `TEXPORT00000000` in a
                subfolder of its own, and one of another team
           WHEN import-texports is run on it
           THEN the team with two is as in --base, a texport_team_twice error names both files
                by their paths from the folder, the other team is imported, and the exit code
                is 1
SE-TED-06  GIVEN a folder with a Texport whose manager is another team's in the save, one whose
                manager the save lacks, and one whose manager is its own team's
           WHEN import-texports is run on it, then with --gameplan
           THEN the first run leaves the first two files' teams as in --base, each with a
                texport_not_imported error that names the manager, imports the third and
                exits 1; the second imports the three files' tactics and exits 0
SE-TED-07  GIVEN a PES 2021 save and a folder with two PES 2019 Texports, whose managers the save has, each
                holding a value that PES 2021 lacks
           WHEN import-texports is run on it
           THEN both are imported, each note of a value changed or left out names its file, and
                the exit code is 0
SE-TED-08  GIVEN an empty folder; one with only a readme; a path that does not exist; the path of a
                Texport itself
           WHEN import-texports is run on each
           THEN it is refused naming the path, with no warning, nothing is written, and the exit
                code is 2
SE-TED-09  GIVEN a folder whose one Texport is of a team the save lacks, and a --base with a .bak beside it
           WHEN import-texports is run with --out equal to --base, then with --out a new file
           THEN the first run leaves the save and its .bak byte for byte as they were, the second
                writes a save whose teams and players are those of --base, and both exit 1
SE-TED-10  GIVEN a running PES of the save's version, and --out its own save
           WHEN import-texports is run without --edit-mode-closed, then with it
           THEN the first run writes nothing and exits 2, naming the game and the flag, and the
                second writes --out
```

The full-look patch's `apply-patch` scenarios (SE-PAT-07 to 11) moved to
`spec/save_editor/acceptance.md` "Acceptance" (worklog 8.36c).
