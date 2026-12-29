**Cells**

The team's name has the messages about the whole export, its logo and its shared folders.

The strip at the foot of a kit's cell is its icon in the game's menus, in the kit's two colors. For a
kit without a `colors.txt`, it shows after a compile.

Point at a cell to see its messages. A click keeps their window open while you fix something, and
Esc closes it. A double-click opens the cell's folder, or shows where the export's `.zip` or `.7z` is.

When someone else made the export, click its team's name, then **Copy messages**, and send them
what you copied.

**After a compile**

- A red cell was compiled, but its errors may have left some files out.
- In a cell with only a red outline, a whole model or folder was left out.

The cell's messages say what is missing.

**Compiling only some exports**

- For one export, right-click its team's name and click **Compile only this export**.
- To leave some out, open the menu beside Compile, click **Show the compile column** and untick
  them. They are ticked again when you hide the column or close the app.

The CPK that **Compile** makes then holds only the exports you compiled, and takes the place of the
one in the game: the teams you left out are not in it.

**Your save**

**Compile** and **Compile for sideloading** also change your save, because that is where the game
keeps how the players look and which boots and gloves they wear. The save you had is kept beside it,
with `.bak` added to its name.

**Changes made in PES**

When you change players in PES's Edit mode, the next compile writes the values of their exports over
your changes. **Bring in PES edits** stands beside Compile while there are any: click it to compare
each changed setting in the export and in PES. To keep a change, write it in the player's
`settings.toml` before you compile, or in his `ingame_face.toml` for the in-game face and hair.

**`quick_compile.bat`**

Double-click it, beside `UTW.exe`, to open this window and compile every export at once. With
**Close after quick compile** on in the settings, the window then closes by itself unless something
went wrong. On Linux, `./utw --gui compiler compile` does the same.

**Sideloading**

It is for trying a change while the game runs, when a compile cannot replace the game's CPKs. The menu
beside Compile has it as **Compile for sideloading**. It empties the game's `livecpk` folder, then
writes loose files into it.

The game reads them only through FoxDen (PES 2018 to 2021) or Sider (PES 2017). Sider needs a
`cpk.root` line for `livecpk` in its `sider.ini`.

**Sizes**

A player's size includes the shared models he wears, and a kit's includes the files it takes from
`Kits/all`.
