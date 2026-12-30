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

When you change players in PES's Edit mode, the next compile writes over the changes that their
exports have another value for. A notice says how many players have such changes, and its **Show**
lists them, with each setting's value in the export and in PES. While you can still keep any of
them, **Bring in PES edits** stands beside Compile and opens the same list. To keep changes, tick
them and click **Bring into the exports**, which writes them into the players' `settings.toml` and
`ingame_face.toml`.

**Compile** first lists the changes that it would write over, when you can still keep any of them.
Tick the ones to keep and click **Bring in and compile**, or click **Compile without them**.
Looking for the changes takes a few seconds for each `.7z` export with changed players.

Compiles started by `quick_compile.bat` write over the changes without asking. If the list is open
when one would start, it says that a compile is waiting, and closing it starts that compile.

Two kinds of changes start unticked: settings that you changed in the export too since the last
compile, marked "changed in both", and those of players who share their folder with others, who
would get them too.

Changes with no box can't be brought in, and the table says why. Here is what you can do about two of
the reasons:

- **In an archive**: unpack the `.zip` or `.7z` into a folder, and take the archive out of the exports
  folder.
- **no ingame_face.toml**: PES draws the in-game face and hair only for players whose folder has that
  file. If the player should wear them, add an empty file with that name to his folder, unless the
  folder has a face model, a link to one, or a `.copy` link.

**`quick_compile.bat`**

Double-click it, beside `UTW.exe`, to open this window and compile every export at once. With
**Close after quick compile** on in the settings, the window then closes by itself, unless something
went wrong or the compile warns that it wrote over changes in the save. On Linux,
`./utw --gui compiler compile` does the same.

**Sideloading**

It is for trying a change while the game runs, when a compile cannot replace the game's CPKs. The menu
beside Compile has it as **Compile for sideloading**. It empties the game's `livecpk` folder, then
writes loose files into it.

The game reads them only through FoxDen (PES 2018 to 2021) or Sider (PES 2017). Sider needs a
`cpk.root` line for `livecpk` in its `sider.ini`.

**Sizes**

A player's size includes the shared models he wears, and a kit's includes the files it takes from
`Kits/all`.
