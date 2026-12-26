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

**Full or Midcup**

A `Full` export replaces the team's kits in the game, and a `Midcup` one adds to what is there. The
window takes `Full` when an export's name does not tell, so check each one: a `Full` export with no
kits puts placeholder kits in place of the team's installed ones.

When the name already has the word after the team, the choice is greyed out. Rename the old export to
change it.

**An export with an error**

It is not upgraded, but the others are. Fix what its message says. When you change the old export, the
window reads it again by itself. For an `unmigrated_content` message, **Fixing unmigrated content**
says what to do for each reason.

**An export that "already exists"**

You upgraded it before. It is not upgraded again, because that would undo what you changed in the
upgraded export since.

- To take it off the list, move the old export out of `old_exports`.
- To upgrade it again, first delete the upgraded export, or move it out of `exports`.
