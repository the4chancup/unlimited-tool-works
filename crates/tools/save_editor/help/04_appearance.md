**When it is locked**

Players' looks can belong to their team's export. The Compiler then writes those
looks into the save through the aesthetics patch, so hand edits here would be
silently overwritten the next time the team is recompiled or patched.

Cups whose looks are compiled from exports turn on the **Aesthetics from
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

For players hidden by their model's own boots ID, such as one the Compiler gave them,
it says "The default body is currently shown", because the save cannot tell that their
model hides them. The strip settings that would interfere with the hidden body
are then not listed here either: the Compiler reports them for a compiled team.

Changing the hide ID in Settings rewrites no save. For players hidden with the old ID
the reading is then "The default body is currently shown", and Show default body leaves
their ID alone (it is no longer the hide ID).
