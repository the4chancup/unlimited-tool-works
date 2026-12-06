**When it is locked**

A player's look can belong to his team's export. The Compiler then writes that
look into the save through the aesthetics patch, so a hand edit here would be
silently overwritten the next time the team is recompiled or patched.

A cup whose looks are compiled from exports turns on the **Aesthetics from
exports** setting, in the Save editor's Settings section, which locks this
screen and every other control that writes the look, such as the Team menu's FPC
items. The setting is off by default, for the cups whose looks live in the save.

**Edit aesthetics anyway**, the checkbox at the top of the Appearance screen while
**Aesthetics from exports** is on, unlocks the controls that write the look until the
program is closed, for the cases the lock does not cover: a team with no export, or a
cup-night fix when recompiling is not an option.

**Full Player Customization**

The reading beside the **Hide default body** and **Show default body** buttons says
that the body is hidden when the player's boots ID is the hide ID from Settings
(55 unless changed) or his skin is Custom.

A player hidden by his model's own boots ID, such as one the Compiler gave him,
reads "The default body is currently shown", because the save cannot tell his
model hides him. The strip settings that would interfere with his hidden body
are then not listed here either: the Compiler reports them for a compiled team.

Changing the hide ID in Settings rewrites no save, so a player hidden with the old ID
then reads "The default body is currently shown", and Show default body leaves his ID
alone (it is no longer the hide ID).
