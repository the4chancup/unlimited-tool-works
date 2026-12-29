The window upgrades every export in the `old_exports` folder beside the app, and leaves the old ones
as they are. The upgraded ones go into the `exports` folder, where the Compiler reads them.

**The save**

An old export does not say which player wears which boots and gloves, nor how the players look: their
skin, build, strip style and in-game faces. All of that is in the save the team was made in, so pick
that one in **Save**. The window fills in your newest save of the PES version picked, which may be
another one. A referee export needs no save.

If you don't have it, tick **Upgrade without the save**. Each boots or gloves folder then goes to
the player its number stands for, so check who wears what. The players' looks are lost, and a
compile gives them the game's default look.

When a row says "The save holds no team named" and the team's name, click its **Browse…** and pick the
save the team was made in. If **Save** already names that one, put the team in it, in PES or with the
Save editor. Once the save is written, the window reads the exports again by itself.

**Full or Midcup**

A `Full` export replaces the team's kits in the game, and a `Midcup` one adds to what is there. The
window takes `Full` when an export's name does not tell, so check each one: a `Full` export with no
kits puts placeholder kits in place of the team's installed ones.

When the name already has the word after the team, the choice is greyed out. Rename the old export to
change it.

**Cancel**

While an upgrade runs, the Upgrade button reads **Cancel**. The exports already upgraded stay in `exports`, and the one being
written is either finished or taken out, never left half done. Click **Upgrade** again to upgrade the rest.

**An export with an error**

It is not upgraded, but the others are. Fix what its message says. When you change the old export, the
window reads it again by itself. For an `unmigrated_content` message, **Fixing unmigrated content**
says what to do for each reason.

**An export that "already exists"**

`exports` already holds a folder with the name of the upgraded export. The old export is not
upgraded, because that would undo what you changed in that folder.

- To take it off the list, move the old export out of `old_exports`.
- To upgrade it anyway, first delete that folder, or move it out of `exports`.

**An export that is "Skipped"**

Another old export upgrades to the same folder, so only the first of the two is upgraded. This happens when an archive is left
beside the folder you extracted from it, and then there is nothing more to do. If they are different exports and you want this
one instead, move the other out of `old_exports`.
