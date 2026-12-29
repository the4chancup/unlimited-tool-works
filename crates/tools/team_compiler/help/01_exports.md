An export is a folder, a `.zip` or a `.7z` that holds one team's models, kits and images:

```text
co Full Spring 2026/
    Players/05 - Bob/        a folder per player: his models, textures and settings
    Faces/  Boots/  Gloves/  models several players wear
    Common/                  models and textures any player can use
    Kits/p1/                 a folder per kit: p1 to p9, and g1 for the goalkeeper
    Portraits/05.png
    Collars/collar_12.fmdl
    logo.png
    colors.txt               the team's colors
    notes.txt                a note for whoever compiles the cup
```

The window checks the exports by itself, and again a moment after anything in the exports folder
changes. To add an export, drop it on the Compiler's window, which copies it into that folder.

**The export's name**

The first word is the team (`co` for /co/) and the second says what the export covers:

- `Full` is everything the team has for the cup. It replaces the team's kits: one the
  export does not hold is no longer offered in the game.
- `Midcup` adds to what is installed. A kit folder in it can leave out `config.toml`, the `kit`
  texture or `colors.txt`, and the kit keeps the installed one.

An export whose name has neither is not compiled. Its row in the window then has a button for
each, which renames the export.

The name of a referee export has `refs` as its first word and needs no second one.

**Names inside the export**

Some wrong names have a button that corrects them: a file with an extra `.txt`, which Windows may
hide (`settings.toml.txt`, `players.txt.txt`), a portrait named `player_05.dds` and a player folder
named `15_Snuffy`. Click the cell or the team's name that shows the problem, then **Rename** under the
problem's text. A `.zip` or `.7z` export has no such button.

**Players**

A player folder's name starts with his number, from 1 to 23 (`05`, `05 Bob` or `05 - Bob`). A
`players.txt` beside `Players` can give the numbers instead, one line per player: `05 Bob` gives
number 5 to the folder `Bob`. It must then list every folder, and can list one folder under
several numbers.

A model's name says which part of the player it is:

- boots: `boots`, or a name ending in `_boots` (`kit_boots.fmdl`);
- gloves: `glove_l`, `glove_r`, `handL` or `handR`, or a name ending in `_` and one of them;
- the face: any other name, or the boots when the folder holds an `ingame_face.toml` or a `.copy`
  link.

On PES 2018 to 2021 several models for one part are merged into one, so the bones they have in common
must be the same in all of them. So must materials of the same name in `.fmdl` files. In `.model` files
those can differ, because the Compiler renames them.

A player folder can sort its files into subfolders of any name. `settings.toml`,
`ingame_face.toml`, `fpc_on`, `fpc_off`, `face.xml`, `face_diff.bin`, `face_diff.xml`,
`fcl_hair_sim.fclo`, a `.copy` link and the `portrait` image are the exception: they go directly in
the player's folder.

**A player with no face model**

Unless he has another player's face (below), he shows no head in the game, because his body model is
expected to bring one. For the head the game builds itself, add an `ingame_face.toml` to his folder.
It sets his face, hair and iris, and an empty one gives the game's default face.

**A player with another player's face**

Add an empty file named after the other player's ID plus `.copy`: with `7511.copy` in his folder, he
has the face and hair of player 7511. A teammate's ID is the team's ID followed by his two-digit
number. The game shows that face in place of his own, so his folder cannot also have a `face_high`,
`hair_high` or `oral` model, a `.face` link or an `ingame_face.toml`.

**Models several players wear**

Put the model in a folder of its own under `Faces`, `Boots` or `Gloves`, then add an empty file with
that folder's name to each player who wears it: `Crocs.boots` stands for `Boots/Crocs`,
`Longhair.face` for `Faces/Longhair`, and `Keeper.gloves` for `Gloves/Keeper`. A player can link one
folder of each kind, and wears it together with any models of his own for that part.

A team has room for 17 shared `Boots` folders and 17 shared `Gloves` folders. One that a single
player links does not count.

**The `Common` folder**

A player uses a file of `Common` through an empty file named after it plus `.common`, at the same
place in his folder: `hair.dds.common` stands for `Common/hair.dds`, and `face/torso.fmdl.common`
for `Common/face/torso.fmdl`. The game then loads one copy of the texture for the whole team.

A model or `.mtl` can also name a texture there by its path, starting with `team_common_folder/`.
The game's own common textures start with `common_folder/`.

**Textures**

Any of `.dds`, `.ftex`, `.png`, `.jpg`, `.bmp`, `.webp`, `.tga`, `.tif` and `.jxl` works, on every PES
version. The sizes the game can load are:

- PES 2015 to 2017: width and height a multiple of 4. A kit's main texture needs powers of two (512,
  1024, 2048), up to 2048.
- PES 2018 to 2021: width or height a power of two.
- Portraits: width and height a power of two.

A normal map saved as an uncompressed `.dds` or `.ftex` needs a name ending in `_nrm`
(`skin_nrm.dds`), because the game only reads compressed ones.

**Mip levels of your own**

The farther the camera is from a texture, the smaller the copy of it the game draws, called a mip level: level 0 is the texture
itself, level 1 half its size, level 2 a quarter, and so on. The Compiler makes these levels from the texture, unless it is a
`.dds` or `.ftex` that carries its own. You can give your own in two ways, to make a part fade or change with the distance.
Both work for the textures of your models, in a player's folder, a shared one or `Common`, and not for kits or portraits.

- An image named after the texture plus `_mip2` gives level 2 (`body_mip2.png`, beside `body.png`). `_mip2-4` gives levels 2 to
  4, and `_mip3+` level 3 and every smaller one. The image can be any size: it is resized to each level. Every level no image
  gives is then made from the texture, even when the `.dds` or `.ftex` carried its own.
- `_mips_alpha` and a list of values at the end of the texture's own name fade its levels one by one, 255 keeping a level as it is
  and 0 making it invisible: `body_mips_alpha255-255-127-0.png` keeps levels 0 and 1, makes level 2 half as opaque and every
  smaller level invisible, since the last value goes on for the levels after it. A level given by a `_mip` image is used as drawn,
  not faded, and its name leaves out `_mips_alpha` and the list: `body_mip1.png` beside `body_mips_alpha255-255-127-0.png`. Models
  still name the texture `body`. A `.dds` or `.ftex` that carries smaller levels has its own faded, and one that carries none gets
  them made if the list has two values or more. A normal map cannot be faded this way.

**Textures that change with the kit**

A model that names the texture `team_kit` shows the kit being worn (`team_gk_kit` for a
goalkeeper's).

For a texture of your own per kit, name the files `pants_kit1.dds`, `pants_kit2.dds` and so on, and
have the model name `pants_kitN`. A kit with no file of its own gets `pants_kitF.dds`. On PES 2015 to
2017 the models of a player's face can change with the kit in the same way (`pants_kit1.model`).

**Materials (`.mtl`)**

A `.model` uses the `.mtl` whose name is the start or the end of its own (`body.mtl` for
`body_high.model`), else `materials.mtl`, else any other. One in the model's own subfolder comes
before one in the player's folder. A material of the model that the `.mtl` does not define gives a
warning, and shows as plain white or as the player's kit.

**Models made for the other games**

PES 2015 to 2017 load `.model` files and PES 2018 to 2021 load `.fmdl` files. Each is converted for
the other games, unless one of the same name is already there in the right format. `.glb` and
`.gltf` models are not read yet.

A `.skl` named after an `.fmdl` gives its skeleton. Without one, the model is taken to be on PES
2021's.

Metal materials converted for PES 2015 to 2017 reflect a built-in image. To replace it, add a texture
named `env` (`env.png`) to the folder.

**Your own `face.xml`**

On PES 2015 to 2017 a face is listed in a `face.xml`, which the Compiler writes from the models' names. A
player folder can hold its own instead, and only the models and `.mtl` files it names are then
used. The exception is the hair: `hair_high_win32.model`, `hair_d_win32.model` and `hair.mtl` are
packed whether or not the xml lists them, because the game loads them by name. The xml names a
file of the folder as `./body.model`.

PES 2018 to 2021 have no `face.xml`, but the Compiler follows yours for them too: it converts only the
`.model` files that the xml names, in the folder or in `Common`, each with the `.mtl` that its entry
names. `hair_high_win32.model` and `hair.mtl` are used here too when the xml doesn't list them. The
`.fmdl` files of the folder are compiled as they would be without the xml. `hair_d_win32.model` is left
out, because it is the hair of a player seen from far away, and those versions have no such model.
Models that the xml lists only at a `level` other than 0 are left out too, because PES 2017 doesn't
show them up close.

**Kits**

A kit folder can carry a label after its number (`p1 - Lakers`). It holds:

- the textures: `kit`, `kit_back`, `kit_chest`, `kit_leg`, `kit_name`, and `kit_mask` for PES 2015 to
  2017 or `kit_srm` for PES 2018 to 2021;
- `config.toml`, the kit config;
- `colors.txt`, the kit's two colors in the game's menus. Without it, a `Full` export takes them from
  the `kit` texture;
- an empty file `icon_<N>` (`icon_7`) for the kit's icon in the menus, up to 23.

A texture in `Kits/all` is used by every kit that lacks it.

The socks are laid out differently on the kits of PES 2015 to 2017 and of PES 2018 to 2021. If a kit
was drawn for the other games, add an empty file named `pre-fox` (drawn for PES 2015 to 2017) or
`fox` (for PES 2018 to 2021) to its folder, and the socks are moved to where they belong.

**Colors**

A `colors.txt` holds one color per line, as `#c11200` or `193 18 0`, after a label if you like
(`Shirt: #c11200`). The one at the export's root gives the team's colors, up to four. A color it does
not give stays as installed.

**Logo**

The logo can have any size: the Compiler makes the three the game needs from it. A `logo_small`
image beside it is used for the smallest.

An image that is not square is fitted inside a transparent square. Name it `logo_crop` to cut its
sides off instead, or `logo_stretch` to stretch it.

**Portraits**

A portrait is an image named by the player's number in `Portraits` (`05.png`, `05 - Bob.png`), or one
named `portrait` in his folder.

**Custom collars**

`Collars/collar_12.fmdl` replaces the game's collar 12, and every kit of the team wears it. An export
can bring one collar, and two teams cannot replace the same one. Collar 105 is taken.

**Hidden bodies (FPC)**

An empty file `fpc_on` in a player's folder hides his body, so that his own model takes its place.
Every kit config of the team then gets the values this needs. The Compiler never takes them out
again: when the team stops using FPC, change them in the kit configs yourself.

Players with `fpc_on` show the team's kit only if one of their models does, most often through a
texture that changes with the kit (`kitN` or `team_kit`). Clothes made as a `.model` for PES 2015 to
2017 can also show it without naming such a texture. When none of a player's models shows the kit, the
Compiler writes his star rating as 0, so that the pre-match screen, where members look at a kit
while picking one, is more likely to show a teammate who wears it. Players with a `.copy` link
keep their rating. For any other player to keep his, put a minus before it in his `settings.toml`
(`star_rating = -7`), but only on special occasions. The star rating exists from PES 2019 on.

**Referees**

A `refs` export holds its referees in `Players`, with the same shared folders as a team's. Its
`players.txt` is required and gives each folder its slots, from 1 to 35: a referee with more
slots shows up more often. A `ref_marker.dds` beside it (the cup's logo, say) is drawn on the
ground under every referee.

The referees go into a CPK of their own, which also holds their kits. The
**Refs CPK name** setting names it.

**For whoever compiles the cup**

A compile gathers the `notes.txt` of the exports it compiles into `teamnotes.txt` in the output folder.

Two folders you can add to the data folder change what a compile makes. The data folder is where the
app keeps its settings: `data` beside `UTW.exe`, or `%APPDATA%\unlimited-tool-works` if you chose your
user folder at the first start (`~/.config/unlimited-tool-works` on Linux).

- `overrides` holds files that go in as they are, each at its path below that folder
  (`overrides/common/etc/TeamColor.bin`). They win over the exports' own.
- `templates` holds files that replace the Compiler's built-in ones:

| File | Replaces |
|---|---|
| `TeamColor.bin`, `UniColor.bin` | The team and kit color files, when no installed CPK has them |
| `UniformParameter18.bin`, `UniformParameter19.bin` | The kit config file, when no installed CPK has it (PES 2018, and PES 2019 to 2021) |
| `placeholder_kit.dds` | The texture of a kit that has none |
| `kit_mask.dds` | The mask of a kit that has none, on PES 2015 to 2017 |
| `body.skl` | The skeleton of boots and hair that have none |
| `face_diff.bin`, `fcl_hair_sim.fclo` | The same files of a face that has none |
| `dummy.model`, `dummy.mtl` | The invisible neck of a PES 2015 to 2017 face that has none |
| `env.dds` | The image converted metal materials reflect |
| `uniform.mtl` | The materials a `.model` collar is read with |
| `DpFileList.bin` | The cup's official list of CPKs |
| `placeholder.cpk` | The empty CPK written for an entry of that list that has none |
| `referees_fox/`, `referees_prefox/` | The files of the referees CPK, each at its path in it (PES 2018 to 2021, and PES 2015 to 2017) |

The team colors, kit colors and kit configs build on those of the CPKs that `DpFileList.bin`
lists before the one being compiled, and in Cup DLC mode on those of the bins CPK
installed in the game, so the teams this compile does not touch keep theirs.

**An export in the old format**

An export in the old format is not compiled. In the window, click **Upgrade** on its row: the
export moves to the `old_exports` folder beside the app, and the Export upgrader opens. Click
**Upgrade** there too. The upgraded copy goes into the exports folder, so it then has a row of its
own here. To upgrade it without the window, see **Running from a terminal** in the Export upgrader's
chapter.

**Two exports of one team**

When two exports are for the same team, neither is compiled. In the window, click **Disable** or
**Move to unused** on the row of the one you don't want. **Enable** brings a disabled one back.
