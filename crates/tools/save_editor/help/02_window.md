**What the list shows**

Only the cup's teams are listed (ids 701 to 920), with the players on their rosters. Saves
made from the game's own data also hold its clubs and national teams: they stay in the save
exactly as they are.

Page Up and Page Down move to the previous or next team's row, or seven rows at a time when
only one team is listed.

**The save's PES version**

The editor reads a save's PES version from the file itself, so the sidebar's version box
stays empty here.

**Reordering a team**

With the filter box empty, drag a player row onto another row of his team to move him to
that slot. The shirt number and the in-game face and hairstyle belong to the slot, so they
stay where they were, but his skin and iris colors move with him.

**Saving while the game runs**

While the game is running, Save and Save as ask first when they write its own save,
`EDIT00000000` (`EDIT.bin` on PES 2015) in its folder under `Documents\KONAMI`. If the game's Edit
mode is open, leave it first, because leaving it can make the game write its own save. **Reload and
Save** then reads that save again, with what the game wrote, and saves it with your changes added.
Under Save as from another file it is still the game's save that is read: only the changes you
have not saved yet are added, not the rest of that file. Where you changed the same thing in both,
your change here wins.

**Saving after a compile**

Compiling writes the players' looks into a save, which may be the one you have open. Save then
reads the file again and adds your changes, so the new looks stay. Where you changed the same thing
in both, your change here wins.

**Editing several players**

Ctrl+click on a player row adds it to the selection or takes it out. Your edits then reach
every selected player:

- Numbers they do not share are greyed out, because there is no one value to show.
- Choices they do not share are blank. Picking one writes it to all of them.
- Skills and COM playing styles that only some of them hold show a mixed mark in their
  checkbox. The first click takes the card from all of them, and the next click gives it to
  all of them.

**The Squad screen**

Cards, in the Show row, picks how the cards show: All gives each card a column with a box to
tick, Owned lists each player's own cards by name, and Short does the same with short names,
the full name showing when the pointer rests on one.

Gold, silver and bronze outlines round the registered positions show the players' medal tiers under the
active ruleset.

The table works like a spreadsheet:

- Shift with an arrow key, Shift+click or a drag selects a block of cells. What you type goes
  into each of them that can take it.
- Space ticks or clears the selected cards while Cards shows All.
- Enter or a double-click on a registered position or a playing style opens its list.
- Ctrl+click adds a cell to the selection or takes it out, and Ctrl with a drag adds a
  block, so cells in different rows and columns can be selected together. What you type,
  Space, a pick from a list and a click on a selected card's box reach each of them that
  can take it. Enter keeps them selected; any other plain click on a cell, an arrow or Tab
  ends them.
- Clicking the empty space below or beside the rows clears the selection.
- Players of the team shown here that were selected together on another screen come as
  their cells in one column.

Clicking a heading, `#` and `Name` aside, sorts the rows here, not in the save. The third click
brings back the roster's order.

**Copy and paste**

On the Squad screen, Ctrl+C copies the active cell, and Ctrl+V pastes into every selected cell
that can take the value.

On the other screens, Ctrl+C copies the selected row, and Ctrl+V pastes it onto another row of
the same kind, or onto every selected player: player rows copy the player's stats (the ones
**Copy/swap stats** lists in **The Player menu**), and team rows copy the team's Gameplan.

To copy one preset or formation alone, click its button on the **Gameplan** screen before
pressing Ctrl+C, and the button of the one to paste over before pressing Ctrl+V.

You can also paste into another save, even one of another PES version.

**Live AATF**

On the tactics pitch, players fielded at a position they are not rated A at have their portrait
crossed out while **Live AATF** is on.
