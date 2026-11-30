Clicking a team's row in the list opens the team view: the team's id and name as
its title, one row holding the name, three-letter short name and two color
fields, the manager and stadium IDs and the **Kit slots…** button, and the
Tactics below. A field the save's version does not hold stays in its place,
disabled, with a note naming the first version that has it.

**Names and colors**

The name and short name fields keep only what the save can hold: the name up to
the save's byte limit (an accented letter counts more than one), the short name
up to three letters, shown upper case.

A color opens a color picker. The numbers beside its field are its red, green and blue
from 0 to 63, as the save stores them and as the game's Create Colour editor shows them,
and the picker's R, G and B fields show and take the same numbers. The picker's other
controls (the square, the hue slider, the hex field and the recent colors) can pick colors
the save cannot hold exactly; the color written is then the nearest one it can.

**Kit slots**

**Kit slots…** opens the kit slot assignments in a dialog (PES 2017 only) and
closes on OK. A bound kit slot is shown as the team id it points at, and the
extra data the game keeps alongside is left as it was.

**The Team menu**

The **Team** menu works on the selected row's team, a player row's own or a team
row's, and writes every filled roster slot in one undoable step:

- **Set edited flag** marks every player of the team as edited.
- **Set boots and gloves IDs for everyone…** opens a small dialog with a box for
  the boot IDs and one for the glove IDs.
- **Set player names to positions** renames every player of the team to his
  registered position's full name.
- **Clear visual flags** (Ctrl+F) clears the face, hair, physique and strip edit
  flags on every player of the team.
- **Hide default body (Enable FPC)** writes long sleeves, a tucked shirt and
  short socks on every player of the team, and a boots or gloves ID of 0 takes
  the hide ID from Settings (55 and 11 unless changed, while a model's own ID
  is kept, as on the Appearance screen).
- **Show default body (Disable FPC)** writes short sleeves, an untucked shirt
  and standard socks on them all, and sets a player's hide IDs back to 0.
- **Import / export team file…** opens a panel beside the views.
- **Save a picture of the formations…** saves a picture of the team's formations
  (below).

On PES 2015 to 2017 both FPC items also turn a Custom skin into Light.

The boots and gloves item, Clear visual flags and the FPC items stay disabled
while the aesthetics lock is on (see the Appearance screen), because they write
what the team's export owns and a hand edit would be overwritten the next time
the team is recompiled or patched. Ctrl+F does nothing while the lock is on.

**The boots and gloves dialog**

The boots can:

- stay **Unchanged**;
- count up from a start ID with **Set values starting from:** (slot 1 gets the
  start, slot 2 the next, and so on; the grey box beside the start shows slot
  23's ID and follows it);
- take one ID with **Set all to the same ID:**.

The gloves can stay **Unchanged**, take each player's boot ID with **Set like
boot IDs**, or take one ID for all.

**Set** writes the IDs and closes the dialog, **Cancel** closes it without
writing. An ID the save cannot hold is refused with a line under the boxes, and
nothing is written.

**Exporting a team file**

The import / export panel's top row exports the team:

- **Team TOML…** writes the team, its tactics and its players with every value,
  the same file the command line's `export-toml` writes;
- **Texport…** writes a file the game's own team import reads (PES 2017 to
  2021). On PES 2018 to 2021 it is a `.ted` file. On PES 2017 it is named
  `TEXPORT00000000`, `TEXPORT00000001` and so on, and the window suggests the
  first free name in the save's folder, where the game's Import Team finds it.
  The editor cannot write a PES 2015 or 2016 Texport, so the button stays
  disabled there.

Neither will write over the save that is open.

**Importing a team file**

Below the panel's top row, **Pick…** opens a team file to import into the selected
team: a Team TOML (`.toml`), a squad file (`.4ccs`), a tactics file (`.4cct`) or a
Texport. PES 2015 to 2017 name their Texports `TEXPORT00000000`, `TEXPORT00000001` and
so on, with no extension, so on a save from those games the file window opens showing
all files. A squad file lists which record goes to which player.

When the picked file carries the ID of the team it was exported from and another team is
selected, a button under **Import into** selects that team, so you can import back onto it
without looking for it in the list.

Tick the sections to bring in:

- **Stats** (abilities, skills, height and the like, and the team's name, short
  name, manager and stadium);
- **Aesthetics** (names, shirt numbers, nationality and age, the look and every
  motion, and the team's colors and kits);
- **Gameplan** (the lineup, the set-piece takers and captain, the players who
  join the attack, the automatic settings' substitution, offside trap, preset
  change and attack/defence levels, and the three presets).

Only the sections the file holds are offered, and Aesthetics stays off while the
aesthetics lock is on.

A file from another PES version is converted, and the values that could not
carry over are listed as notes, in groups that open to show their lines. If a
ticked section holds a value the save cannot take, the reason stands under the
choices and Apply is disabled; untick that section to import the rest.

**Apply** writes the ticked sections as one undoable step, unsaved until you
save. When the team already holds every value the ticked sections would write
(its own file, or a file applied already), Apply stays disabled and the panel
says so.

**Saving a picture of the formations**

**Save a picture of the formations…** writes a PNG of the team's formations, a
row per preset and a column per formation, for checking a team's shapes or
sharing them. Its dialog asks for:

- the **Folder**, `formations` in UTW.exe's folder until you save a picture
  elsewhere, then the last one used; **Browse…** picks another;
- the **File name**, the team's name (`f.png` for /f/).

Three checkboxes under them shape the picture:

- **With each preset's settings beside its row** lists each preset's Formation
  settings in a column beside its row, with its Advanced instructions on PES
  2017 to 2021, and adds a line under the formations with the team's Automatic
  settings.
- **Portraits** draws the players' portraits. It starts matched to
  **Portraits** on the formation bar, and changing it here does not change the
  bar.
- **Without the pitch's grain (smaller file)** paints the pitch plain.

If the file is already in the folder, **Save** asks before replacing it. The
notice that says the picture was written has an **Open folder** button.
