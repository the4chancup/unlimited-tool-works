**What `compile` builds**

`compile` builds exports for PES 2015 to 2021: the models of the players in the roster, kept in
each player's own folder (face models, boots and gloves), with their textures, their portraits
and kits, and everything else this page describes.

A model is boots when its name is `boots` or ends in `_boots`, such as `kit_boots.fmdl`
(`redboots.fmdl` is not boots). It is gloves when its name is `glove_l`, `glove_r`, `handL` or
`handR`, or ends in `_` and one of them. A name may also carry a kit number
(`boots_kit1.fmdl`, `glove_l_kit2.fmdl`).

**Portraits**

A portrait is a `portrait` image in the player's folder, or an image in the `Portraits`
folder named by his number from 1 to 23, alone or followed by a space or a `-` and any text
(`05.dds`, `05 - Bob.dds` or `05 Bob.png`). Any other file in `Portraits`, or any file
in a subfolder of it, is `portrait_name_invalid` and is left out. A player with both gets one
portrait when the two files are identical. Two that differ are the line `portrait_conflict`,
and the whole export is skipped, since the compiler cannot tell which one is meant.

On PES 2017 to 2021, when a player in a team export has no portrait in either place, he gets
the warning `portrait_missing` and is compiled without one. In a `Midcup` export he is reported
only when the CPKs installed before the one being compiled hold no portrait for him either.

**Textures**

A texture (a player's, a shared folder's, a Common one, a kit's or a portrait) can be a
`.dds`, `.ftex`, `.png`, `.jpg`, `.bmp`, `.webp`, `.tga`, `.tif` or `.jxl` file (`.jpeg` and
`.tiff` work too). Each one is converted to a format the chosen PES version reads: BC3, or BC1
when the image has no transparency at all.

A `.dds` or `.ftex` stored uncompressed stays uncompressed on every version, with two
exceptions: a normal map (below), and a kit's main `kit` texture on PES 2015 to 2017, since
those versions write the season's logos into it in memory and crash on an uncompressed one.
A `.dds` or `.ftex` already in a format the version reads keeps its compressed blocks, packed
into the version's own container (a `.dds` as an `.ftex` on PES
2018 to 2021, a `.ftex` as a `.dds` on PES 2015 to 2017). Whatever its codec, a `.dds` or
`.ftex` keeps the mip levels it brings (the smaller copies of itself the game needs), and an
image of any other kind has its mip levels generated for it.

A portrait is the exception: the game reads it as a `.dds` on every version, so a `.dds`
portrait is kept as it is. A `.dds` portrait under a DX10 header gets the header the game reads
for its format, its pixels unchanged, reported as `portrait_header_rewritten`, except an
uncompressed one no other header can describe, which is converted. A portrait in any other
format becomes a BC3 `.dds` of the same size, its mip levels made anew. For PES 2015 to 2018,
which cannot read BC4, BC5 or BC7, a `.dds` portrait in one of those formats, under either
header, is converted like any other image.

A texture whose name ends in `_nrm` (`skin_nrm.png`), or in `_nrm` and a kit number
(`pants_nrm_kit1.png`), is a normal map. It is always compressed, even when stored
uncompressed: the game reads a normal map in the compressed layout.

**One texture or model per kit**

A texture named with `kit1` to `kit9` (`pants_kit1.dds`, `pants_kit2.dds`) is the one the game
shows when that kit is picked before a match. The model that uses it names `pants_kitN`
instead, and the game puts the picked kit's number in place of the `N`. A texture named `kitF`
(`pants_kitF.dds`) is the set's fallback, the file a kit number with no variant of its own
gets. It is never used under its own name, so a model naming `pants_kitF` finds nothing.

Old exports named a kit's textures with `u0`, three letters or digits, then `p` (or `g`, the
goalkeeper's) and a digit (`kit6_u0827p0.dds`, `u0714g1`). That spelling is refused with the
error `kit_token_old`: a player, Boots or Gloves folder holding it in a file or folder name,
or in a path one of its models, `.mtl` files or its `face.xml` names, is left out, and in
`Common/` only that file or folder is. Write `kit1` to `kit9`, `kitN` or `kitF` instead
(`gk_kit` and the same ending for a goalkeeper's); `export-upgrader upgrade` respells it in
an old export.

When the team has a kit number (a `p1` to `p9` folder in `Kits`, and the goalkeeper's `g1` goes
with the number picked) with no texture of its own, it gets the set's fallback (`kitF`, else
the lowest variant). For PES 2018 to 2021 the fallback is written once as `pants_kitN`. For PES
2015 to 2017 it is copied under the missing number's name, so the game never shows a missing
texture. The warning `kit_variant_missing` names the texture, the kit and the copied file, and
fires only when the set has no `kitF`.

Per-kit models (`pants_kit1.fmdl` beside `pants_kit2.fmdl`, or `.model` files, or a mix of the
two) need a `face.xml` to name them. On PES 2018 to 2021, and on PES 2015 to 2017 in a shared
boots or gloves folder and in a folder holding `ingame_face.toml`, the set's fallback is used
(a model in the other game's format, converted, or a `.model` with its `.mtl`) and the other
variants are left out. The warning `kit_variant_model_left_out` says so.

On PES 2015 to 2017 a face's set is listed once in the `face.xml`, as `pants_kitN`. Every
variant is packed, and the game loads the one for the kit picked. Each variant's `.mtl` goes by
the same rule (`pants_kit1.mtl` and `pants_kit2.mtl`, or one `pants.mtl` for all), and the
warning `kit_variant_mtl_differs` names a variant whose `.mtl` would not be found that way. A
kit number the team has with no model of the set gets the fallback's model copied for it, as a
texture does (its `.mtl` too when that is the variant's own, `pants_kit1.mtl`), so the game
never shows the player without that part. The `kitF` model and its `.mtl` are never packed
under their own names, and the warning `kit_variant_missing` names the set, the kit and the
copied model only when there is no `kitF`. The same holds for a set a player's own `face.xml`
names.

**Textures that cannot be used**

Six lines name a texture that cannot be used, each with the file:

- `texture_too_small`: a side under 4 pixels.
- `texture_not_div4`: for PES 2015 to 2017, a width or height that is not a multiple of 4
  (1000 is one, 1002 is not). A texture that stays uncompressed (see **Textures**) does not
  get this finding.
- `texture_not_pow2`: a portrait whose width or height is not a power of two (256, 512,
  1024, ...), or, for PES 2018 to 2021, a texture with mip levels when neither its width nor its
  height is. A `.png` or other image always gets mip levels, and a `.dds` or `.ftex` with a
  single level passes at any size.
- `kit_texture_too_big`: for PES 2015 to 2017, a kit's main `kit` texture, its own or the one
  from `all`, wider or taller than 2048 pixels or with a side that is not a power of two.
- `texture_type_mismatch`: a file renamed to another format instead of resaved, such as a PNG
  called `skin.dds`.
- `texture_codec_unsupported`: a `.dds` or `.ftex` in a format the compiler does not read (BC6H
  for one), or a 16-bit or interleaved `.tga`. Resave it.

`check` and `compile` both report them from each file's header alone, so `check` finds them too, except a
codec that only the conversion finds unreadable (BC6H): `compile` reports that one. What is left
out depends on where the texture is:

- a player's or shared folder's texture leaves out the whole folder;
- a kit's texture leaves out the whole kit (a texture in `all` leaves out every kit using it);
- a `Common` texture leaves out only that file: the rest of `Common` is still built, and a
  player linking that file is left out with the line `link_target_dropped`;
- a portrait leaves out only that portrait.

A `Common` texture that `compile` fails to convert, after those checks
(`texture_codec_unsupported`, or `folder_pack_failed` for a file cut short past its header),
leaves out every texture of its folder (`Common/` itself, or the subfolder it is in).

The `pass_through` setting keeps a folder or file with errors instead of leaving it out, though
some errors leave it out even with the setting on. With `pass_through` on, a texture with
`texture_too_small`, `texture_not_pow2` or `kit_texture_too_big`, a portrait included, is kept
and converted as it is. A renamed one is still left out, and so is one with `texture_not_div4`,
which PES 2015 to 2017 cannot load at all, or with `texture_codec_unsupported`.

A texture whose header cannot be read at all (not a texture, or cut short before its header
ends) is the line `texture_unreadable`. It is left out the way a texture with
`texture_too_small` is, but `pass_through` does not keep it. A texture that cannot be packed for
any other reason is reported as `folder_pack_failed`, naming the file, and its folder is left
out.

**The team's logo**

The team's logo is one image at the export's root named `logo` (`logo.png`), in any of the
image formats above and of any size: `compile` makes the game's three logo sizes (512, 256 and
128 pixels square) from it. An image named `logo_small` beside it is used for the smallest size
instead, when you want a different picture there.

Every team needs its logo, so a `Full` team export with no `logo*` file at its root is the
error `logo_missing`, and the export is compiled without one.

An image that is not square is fitted inside a transparent square, unless its name ends in
`_crop` (`logo_crop.png`: the middle square is kept and the sides are cut off) or `_stretch`
(the whole image is stretched to a square). `_fit` spells the default out. The note
`logo_fit_applied` says which was done. The warning `logo_upscaled` names an image the compile
enlarges to the size it is made into, which makes it less sharp.

A `logo` image at the export's root that is not a readable image, or whose name carries a tag
the compiler does not know (`logo_foo.png`, `logo2.png`), is the line `logo_file_invalid`, from
both commands, and the logo is left out even with `pass_through` on (a bad `logo_small` image
leaves out all three sizes). A `logo_small` image needs a `logo` beside it
(`logo_small_without_main`), and two images for one size are `logo_role_duplicate`: either way
no logo is built.

**Kit textures and configs by version**

For PES 2015 to 2017 a kit's `kit_mask` texture is built, and a `Full` export's kit without one
gets the compiler's built-in mask. A `kit_srm` texture gets the line `kit_texture_not_used`:
these versions do not read it, so it is not built, and the rest of the kit is. For PES 2018 to
2021 it is the other way round: the `kit_srm` is built, a kit without one gets none, and a
`kit_mask` gets the line `kit_texture_not_used`. Kit configs go into the CPK as loose files, one
per kit in the team's folder, and for PES 2015 to 2017 there is no `UniformParameter.bin`.

**Boots, gloves and shared folders**

A player's own boots and gloves get the ID reserved for his roster slot, the same number for
both. On PES 2018 to 2021 a face model whose vertices are weighted to the hand bones (`skh_`)
has its hands cut off at the wrist into the player's gloves at compile time, which the note
`model_hand_split` names. A model named as boots or gloves is never cut.

A shared `Boots` or `Gloves` folder that players point at with a link file (an empty
`Crocs.boots` in the player's folder names `Boots/Crocs`) is built once, with its own textures,
under one of the 17 IDs the team keeps for shared boots folders (and 17 more for gloves
folders). The IDs are given out in the folders' name order (`Apple` before `Zebra`). A folder
linked plainly (by the link file alone, not combined with boots or gloves of the player's own,
below) by just one player takes that player's own ID instead. Either way, a player linking it
plainly gets no boots or gloves of his own.

A player folder holding both a link file and boots (or gloves) of its own combines the two on
PES 2018 to 2021, and on PES 2015 to 2017 when it also holds `ingame_face.toml`. The shared
folder's models join the player's own boots (or gloves) under the player's ID, its textures
travel with them, and the line `link_combined` says so. On PES 2018 to 2021 his own boots or
gloves are any of these:

- a model of his;
- one a `.common` link brings in;
- a boots or gloves model of a `Faces` folder he links;
- for gloves, the hands cut off a face model of his or of a `Faces` folder he links.

On PES 2015 to 2017 without `ingame_face.toml` the link keeps its plain meaning, and the
player's own boots and gloves models are parts of his face. The shared folder is still built on
its own for any player linking it plainly.

A link to a shared `Faces` folder (`Longhair.face` names `Faces/Longhair`) always combines: the
shared folder's face models become part of the player's face, beside any face models of the
player's own. Its face diff (`face_diff.bin` or `face_diff.xml`) is used only when the player's
folder has neither, and its `fcl_hair_sim.fclo` on PES 2018 to 2021 only when the player's
folder has none.

**Links to the `Common` folder**

A player can also load a model kept in the export's `Common` folder through an empty link file
named after it plus `.common` (`legs.fmdl.common` directly in the player's folder names
`Common/legs.fmdl`). On PES 2018 to 2021 the game cannot read a model from there, so the Common
model is built into the player's own face, boots or gloves as if it were a model of the same
name in the player's folder, and merged with the player's models of that name. Its name says
which of the three it joins: `legs.fmdl.common` is face content, reported as
`fmdl_fcl_hair_fallback` like a local `legs.fmdl`. A skeleton file named after it in `Common`
(`Common/legs.skl`) comes with it.

On PES 2018 to 2021 a `.model` in `Common` works the same way (`legs.model.common`): it is
converted for each player linking it, with the `.mtl` a link finds (a `.mtl` named like it
beside the link, else one beside the model in `Common`, else one beside the link, else one in
the player's or shared folder holding the link). A `.fmdl` of the same name in `Common` is used
instead when there is one. A converted model's `.mtl` path into the team's PES 2015 to 2017
Common folder (`model/character/uniform/common/team_folder/skin.dds`, or
`team_common_folder/skin.dds` written short) is pointed at a texture of that name in the
model's own folders (a `skin.dds` of the player's). Otherwise it is pointed at the team's
Common output, whether `Common` holds that texture or not, and `fmdl_texture_not_found`
reports one nobody supplies (below).

The textures in `Common` (image files directly in it, and on PES 2015 to 2017 the image files
of a subfolder too) are built once for the whole team, whether a player uses them or not. A
Common model's textures of those names are read from there, so twenty players sharing one
Common model share one copy of its textures.

A player's own models can use a texture in `Common` the same way: an empty file named after it
plus `.common` (`hair.dds.common` directly in the player's folder, for `Common/hair.dds`) makes
the player's models use the team's one copy of `hair`, instead of a copy of the player's own.
The folder holding the link must not also hold a texture named `hair`, whatever its format
(`texture_stem_conflict`: `hair.png` beside `hair.dds.common` is one).

A shared `Faces`, `Boots` or `Gloves` folder can hold links too, in it or in any
subfolder, standing for the `Common` file at the same path: for PES 2018 to 2021 they
work as a player's do, a texture link, a model link (a `Boots` folder holding only
`boots.fmdl.common` has boots) and a `.mtl` link alike. For PES 2015 to 2017 its links
are not read yet: each is reported as `file_not_used`. The rest of its tree follows a player
folder's rules at any depth, except that a shared link, a marker, `settings.toml` or
`ingame_face.toml` anywhere in it is `file_type_disallowed`. As in a player folder, a face file
(`face.xml`, `face_diff.bin`, `face_diff.xml`, `fcl_hair_sim.fclo`) below a subfolder is
`file_type_disallowed` too.

**Merged models and conflicts**

A model of the player's own and a Common model must not define a material of the same name
over textures kept in different places (the player's folder and `Common`): that is a
`merge_material_conflict`. When a texture in `Common` cannot be packed for a reason other than
the texture lines above, the line `folder_pack_failed` names it in `Common`. No texture of the
`Common` folder or subfolder it is in is built, and the players linking Common models are
still built.

Several boots models in one folder (`a_boots.fmdl` beside `kit_boots.fmdl`), several gloves
models for one hand, or several face models under one name (`face_high.fmdl` beside
`old_face_high.fmdl`) are, on PES 2018 to 2021, merged into one model in the alphabetical order
of their file names, reported as `fmdl_merged`. On PES 2015 to 2017 only boots models merge,
those of a shared `Boots` folder or of a player whose folder holds `ingame_face.toml`, reported
as `model_merged` (below).

Models merged into one must agree with each other: a material they define differently is
reported as `merge_material_conflict`, and skeletons that differ (one model with a skeleton
file and one without, two different files, or a bone placed differently) as
`skl_merge_conflict`. Either leaves that folder's face, boots or gloves out of the CPK. The rest
of the folder is still built, so the player shows in the game with that part missing (a player
with boots only and no face model of his own shows no head). Treat the folder as broken until
the error is fixed.

A texture under one name in two of the places a player's models come from (the player's own
folder, a shared folder it combines) is packed once when the two files are the same. A texture
`.common` link is the same only as another link to the same `Common` texture, never as a real
file, even one with the same content. When they differ, the player's own file wins, as a
texture link of his in that place does: every model of his, the shared folder's included, uses
his. The line `shared_texture_overridden` names the texture and the shared folder, so an
override you meant is visible and one you did not is caught. When two shared folders he
combines hold different files of one name, his whole folder is left out of the CPK, and the
line `shared_texture_conflict` names the texture and every package holding it
(`packages=face,boots`).

An export whose shared boots folders, or shared gloves folders, need more shared IDs than the
team's 17 of that kind have free is skipped by both commands with the error
`boots_id_pool_exhausted` or `gloves_id_pool_exhausted`, naming the count.

**Models named for no part**

On PES 2018 to 2021 a model whose name says nothing about what it is (`torso.fmdl`) is taken
for face content and merged into the face's `fcl_hair.fmdl`. The line `fmdl_fcl_hair_fallback`
names it, so boots and gloves models must say so in their names.

In a shared `Boots` or `Gloves` folder nothing can be face content. A model anywhere in it not
named as boots or gloves (`hat.model` in `Boots/Mud`), and on PES 2018 to 2021 a `.common` link
to one not named so (`glove_l.fmdl.common` in `Boots/Mud`), is the error `fmdl_name_invalid`
(`model_name_invalid` for PES 2015 to 2017). The folder is left out with the players linking it
(`link_target_dropped`). A shared boots or gloves folder holding no model of its kind (on PES
2018 to 2021 a `.common` link to one counts) gets no ID. When a player links it with no model of
his own for that part, it is reported as the warning `shared_folder_no_model`, and the player
wears the game's own.

**Skeletons and face files**

On PES 2018 to 2021 a skeleton file named after a model (`kit_boots.skl` beside
`kit_boots.fmdl`, `fcl_hair.skl` beside `fcl_hair.fmdl`, `torso.skl` beside `torso.fmdl`,
`boots.skl` beside a shared folder's `boots.fmdl`) is packed as the part's skeleton under its
slot's name (`boots.skl` for a boots model, `fcl_hair_sim.skl` for a face's `fcl_hair` part).
One named after a gloves model pairs with nothing and is `file_not_used`. Boots and hair
without one get the standard body skeleton. On PES 2018 to 2021, a skeleton named after a
`face_high`, `hair_high` or `oral` model has no place in the game's face package: it is left
out and reported as `skl_no_slot`. On PES 2015 to 2017 no `.skl` is packed: the bones of one
beside an `.fmdl` go into the `.model` that `.fmdl` is converted to.

A face folder with no face diff (`face_diff.bin` or `face_diff.xml`) gets the bundled default
file. On PES 2018 to 2021 an `fcl_hair` model without `fcl_hair_sim.fclo` beside it gets the
bundled file of that name too.

A face folder may give its `face_diff.bin` as text instead, in a `face_diff.xml`: the file in
base64, alone or inside a `<dif>` element, the way an older face folder's `face.xml` holds it.
It is decoded and packed as the face's diff (`face_diff.bin` on PES 2018 to 2021, the face's
`<dif>` on PES 2015 to 2017), and counts as one. The player's own face diff, in either form, is
used over a linked `Faces` folder's.

Both commands report a face diff that cannot be used as `face_diff_invalid`, naming the file
and the reason: text that is not base64, a `<dif>` holding elements, bytes that are not a face
diff, or a file shorter than its own header says, which the game would read past the end of.
They also report a folder holding both `face_diff.bin` and `face_diff.xml` as
`xml_dif_conflict`, so `check` finds both problems too. Either leaves the whole folder out of
the CPK, even with `pass_through` on, and a player linking a `Faces` folder left out this way
is left out too, with the line `link_target_dropped`.

**Subfolders in a player's folder**

A player's folder may sort its files into subfolders of any name and depth. Each file there is
what its name says, exactly as in the folder itself: `parts/boots.fmdl` is the boots. On PES
2018 to 2021 a model in any subfolder goes into `fcl_hair.fmdl` when the model is not named as
face, boots or gloves, reported as `fmdl_fcl_hair_fallback` with its subfolder in the name
(`parts/torso.fmdl`). A skeleton file pairs with the model beside it in the same subfolder,
textures from any subfolder are packed with the player's other textures, and parts in a
subfolder are merged with the folder's own models and with a linked shared folder of the same
kind.

Only the files directly in the player's folder count as `ingame_face.toml`, `fpc_on` or
`fpc_off`, `settings.toml`, or a face file (`face.xml`, `face_diff.bin`, `face_diff.xml`,
`fcl_hair_sim.fclo`): one of those inside a subfolder is reported as `file_type_disallowed`. A
link file in a subfolder works as it does in the folder itself, and a `.common` link there
names the `Common` file at the same path (`face/torso.fmdl.common` names
`Common/face/torso.fmdl`).

A `.txt` note (`notes.txt`) in a player or shared folder, or in `Common`, is allowed: nothing
reads it, so it is reported as the warning `file_not_used`.

**A player with no face model, and the in-game face**

A player folder with no face model, and no `Faces` link or (on PES 2015 to 2017) `face.xml` of
its own bringing one, still gets a face folder, an empty one, so the game shows no head for
that player. That is the usual case when a body model brings its own head.

A file named `ingame_face.toml` in the player's folder gives him the in-game face instead: the
head the game builds from his face, hair and iris, which the file sets (`iris_color`, `[face]`,
`[hair]`, the keys `settings.toml` held before). An empty file gives the game's default face.
No face folder is built, and a model that would have gone into the face (`torso.fmdl`,
`fcl_hair.fmdl`) becomes part of the player's boots, with its skeleton file, and is not
reported as `fmdl_fcl_hair_fallback`. The file's old names, `ingame_face` and
`ingame_face.txt`, are the error `ingame_face_marker_renamed`: the file is ignored. A
`face_high`, `hair_high` or `oral` model, a `.common` link to one, or a `Faces` link in a folder
holding `ingame_face.toml` is the error `ingame_face_explicit_face_model`, and the player's
folder is left out.

A face file in a folder that builds no face is not used, and both commands report it as
`face_file_not_used`. The face files are `face_diff.bin` and `face_diff.xml`,
`fcl_hair_sim.fclo` on PES 2018 to 2021, and on PES 2015 to 2017 a member's own `face.xml` in a
folder holding `ingame_face.toml`. A folder builds no face when it is:

- a player folder with no face model, no `Faces` link bringing one and, on PES 2015 to 2017, no
  `face.xml` of its own;
- a shared `Faces` folder with no face model and no such `face.xml`;
- a shared `Boots` or `Gloves` folder.

**Faces on PES 2015 to 2017: the `face.xml`**

For PES 2015 to 2017 every `.model` of a player folder without `ingame_face.toml`, boots and
gloves included, goes into the player's face, listed in a `face.xml` that `compile` writes with
each model's type read from its name.

A player folder may hold its own `face.xml` instead (directly in it, not in a subfolder), and
both commands check its content. What is known not to work leaves the folder out:

- a file that does not parse;
- a root other than `<config>`;
- a `<model>` without `type` or `path`;
- a `./` or Common reference to a file the export does not hold;
- a Common path naming a folder other than `team_folder` or a folder after `common_folder/`
  (the game's own folder, where a reference names only a file directly below it), or spelled
  `common/` (the CPK's own root folder, which no reference names);
- on PES 2016, a model name not starting with `face_high_`, `hair_high_` or `oral_`;
- a `<dif>` beside a `face_diff.xml` (not beside a `face_diff.bin`: the `<dif>` is for PES 2015
  to 2017, the bin for PES 2018 to 2021).

What the compiler cannot vouch for is kept and warned about: an unknown element, attribute or
`type`, a `ratio` that is not a number, a path it cannot check, and more than one `face_neck`
entry. A `.model` of the folder the xml does not list is `xml_model_unlisted`, and it is not
packed. A `level` other than 0 is noted.

`compile` writes the xml back with these changes:

- its `./` files each packed under the name its reference gives;
- each Common model's path written with the team ID in place of `team_folder`;
- the `face_neck` stand-in appended when no entry has that type (`xml_face_neck_added`);
- for PES 2015, `uniform` written `uniform_sub` (`xml_uniform_pes15`).

Only the models and `.mtl` files the xml names are packed, and its own `<dif>`, else the
folder's face diff, is the face's. For PES 2018 to 2021 the xml is ignored, reported as
`xml_ignored_fox`, and the folder's models compile as they would without it.

On PES 2015 to 2017 a `face.xml` in a shared face folder is checked the same way, in that
folder, and becomes the xml of every player's face linking it. Each of his own models it does
not name gets the entry a generated xml would give it, after the xml's own entries, and his own
face diff, when he has one, wins over the xml's `<dif>`. A player folder linking a shared face
must not hold a `face.xml` of its own: holding one, whether or not the shared folder has one, is
`xml_shared_face_conflict`, which leaves his folder out even with `pass_through` on. On PES 2015
to 2017 a `face.xml` in a shared boots or gloves folder is ignored, reported as
`xml_ignored_shared`. On PES 2018 to 2021 any folder's own `face.xml` is ignored as
`xml_ignored_fox`.

On PES 2015 to 2017 a face model whose vertices are weighted to the hand bones (`skh_`) has its
hands cut off at the wrist at compile time, which the note `model_hand_split` names. The rest
keeps the model's place, and the hands of `body.model` become two more models of the same face,
listed as its left and right gloves with the same `.mtl`. A model named as boots or gloves, or
one a `.common` link brings in, is never cut. Nor is any model of a face with a `face.xml` (its
own or its linked shared face's), which lists what the face loads.

With `ingame_face.toml`, every `.model` but a glove (`shirt.model` and `torso.model` included)
becomes part of the player's own boots, written as one `boots.model` with one `boots.mtl` in his
own boots folder. Several are merged into one, reported as `model_merged`, and a linked `Boots`
folder beside them is merged in too, reported as `link_combined`. Parts that define one material
differently (`merge_material_conflict`), one bone differently (`skl_merge_conflict`) or carry
different header flags (`model_merge_flags_conflict`) leave the player's boots out, the error
telling which. His gloves (`glove_l`, `glove_r`, `handL`, `handR`) go to his own gloves folder,
each written as a linked `Gloves` folder's models are (below), none merged. A linked `Gloves`
folder beside them adds its models, reported as `link_combined`, the player's own model or
`.mtl` replacing the linked folder's file of the same name.

With `ingame_face.toml`, a `.common` link to a model (`kit_boots.model.common`,
`glove_l.model.common`) makes the Common model one more part of his boots or gloves, copied into
his own folder with the `.mtl` it uses (found as for any link, below). A Common `.fmdl`
(`legs.fmdl.common`) is converted into the part as his own are, and a link to a `.mtl` that one
of his models uses is copied in the same way. The textures a Common `.mtl` names stay in the
team's Common folder.

A face with models but none of type `face_neck` (a `face_high` model is one) gets an invisible
stand-in, reported as `xml_face_neck_added`. For PES 2015 a model typed `uniform`
(`body_uniform.model`) is listed as `uniform_sub` instead, reported as `xml_uniform_pes15`. A
player or shared folder holding a `face_edithair.xml` or a `hair.xml`, anywhere in it, is the
error `edithair_unsupported` for PES 2015 to 2017, and the folder is left out. Both commands
report it.

A linked `Faces` folder is copied into the face of each player linking it. A player who also has
face models of his own gets the line `link_combined`, his own model or `.mtl` replacing the
linked folder's file of the same name. A linked `Boots` folder's `.model` is written once as
`boots.model` with the `.mtl` it uses as `boots.mtl`, several merged into one and reported as
`model_merged`. A linked `Gloves` folder's models are written once at their paths, and the
`.mtl` files they use at the folder's root, each named by its path below the folder with `/`
written `_` (`grip/glove_r.mtl` as `grip_glove_r.mtl`), all in lower case. The models are
listed in a `glove.xml` that `compile` writes. The textures of either sit beside the models.

**Which `.mtl` a model uses**

Each model uses the first `.mtl` found in its own folder, then in the player's or shared folder
holding it: one whose name is the start or the end of the model's name (`body.mtl` for
`body_high.model`; a model named as the game packs it is read without the `oral_` and `_win32`
around its name, so `fbm.mtl` for `oral_fbm_u_win32.model`), then `materials.mtl`, then any.

For PES 2015 to 2017, and for PES 2018 to 2021 when no `.fmdl` of its name is beside it, a model
with no `.mtl` to use is the error `model_material_undefined`, and the folder holding it is left
out, even with `pass_through` on. A model using a material its `.mtl` does not define is
`model_material_undefined` too, naming the `.mtl` and the missing materials. The folder is left
out unless `pass_through` is on, which keeps it as it is, and the game then draws those parts
with its fallback material. Both commands report either.

**The `Common` folder on PES 2015 to 2017**

For PES 2015 to 2017 the models, `.mtl` files and textures in `Common` are written once into
the team's Common folder in the game, which loads them from there. A `.common` link to a model
(`legs.model.common`) lists the Common model in the player's `face.xml`, using a `.mtl` named
like it beside the link, else the one found beside the model in `Common`, else one found as
above.

A `.fmdl` in `Common` is converted once there, with the `.skl` of its name as its pose, and its
materials are written as a `.mtl` of its name. A `.mtl` of that name in `Common` too is two
files of one name, and the Common models are left out with `folder_pack_failed`. A link to the
`.fmdl` (`legs.fmdl.common`) lists it with those materials, not a `.mtl` of the player's. A
`.fmdl` beside a `.model` of the same name in `Common` is left out for the `.model`, which a link
to the `.fmdl` then lists.

A link to a `.mtl` (`body.mtl.common`) counts as that `.mtl` sitting beside the link, and a link
to a texture points the player's `.mtl` files at the Common texture.

**Kits with missing or unused files**

A kit folder of a full export with no `kit` texture, its own or the one from `all` (an empty kit
folder included), is built with a magenta and black checkerboard in its place and reported as
`kit_placeholder`, so a kit nobody drew shows as missing in the game. A kit texture whose name
the compiler does not build (`kit_spec.dds`) is left out and reported as `kit_texture_not_used`,
as the `kit_mask` or `kit_srm` map the version does not read is (above). A kit's `config.toml`
that cannot be read (not UTF-8 text, a value of the wrong type or out of range) is reported by
both commands as
`kit_config_invalid`, naming the error, and the kit is left out, even with `pass_through` on.

**Model conversion**

For PES 2015 to 2017 `compile` builds:

- a player folder's own `.model` files with their `.mtl` files, textures and face diff;
- its `.common` links to a `.model`, an `.fmdl`, a `.mtl` or a texture;
- the linked shared `Faces`, `Boots` and `Gloves` folders;
- the `.model`, `.mtl`, `.fmdl` (converted, with its `.skl`) and texture files of the `Common`
  folder;
- the kits, the export's `.model` and `.fmdl` collars, and the portraits and the logo.

A player's `.fmdl` models (with `ingame_face.toml`, the `.fmdl` parts of his own boots and
gloves), and a linked shared `Faces`, `Boots` or `Gloves` folder's, are converted to `.model`
files with their materials. A file in a model folder that no package reads (a skeleton pairing
no model, a link to a file of a kind nothing reads) is left out and reported as the warning
`file_not_used`. A `.fmdl` beside a `.model` of the same name is left out for the `.model`. A
`.skl` of a converted model's name gives its pose, and `fcl_hair_sim.fclo` is not used.

A converted model moved onto the target version's skeleton is noted as `skeleton_retargeted`,
and one that cannot be converted leaves the face, boots or gloves it is part of out with
`model_conversion_failed`. A player's own `.model` whose bones sit on another version's skeleton
is moved onto the target version's too, its `.mtl` packed as written. A model a member's own
`face.xml` lists is packed as it is, and so is a `.model` collar when it sits on the version's
own body.

A metal material (a Fox `fox3ddf_ggx` one) converted this way reflects the compiler's
environment map, written beside the player's textures, or a shared `Boots` or `Gloves` folder's,
as `env.dds`. An `env` texture of the folder's own (`env.dds`, `env.png`), or the Common one its
`env.dds.common` link names, is used instead. A `Common` folder's `.fmdl` gets the map in the
team's Common output, or the `env` texture of the `Common` folder. A `templates/env.dds` in the
data folder (the folder holding the settings file) replaces the built-in map.

For PES 2018 to 2021 a player's own `.model` models, and a shared folder's, are converted to
`.fmdl` with the `.mtl` they use. A `.model` beside a `.fmdl` of the same name is left out for
the `.fmdl`, with its `.mtl`. A converted model is checked again as the `.fmdl` it becomes. One
whose conversion fails, or that comes out with a vertex more than 5000 units from the origin, is
reported as `model_conversion_failed` or `vertex_too_far_from_origin`, and its package (face,
boots or gloves) is left out, even with `pass_through` on. A player's own `.fmdl` whose `.skl`
poses it on a skeleton other than the target version's is moved onto the target version's
skeleton, noted as `skeleton_retargeted`. One without an `.skl` is taken to sit on PES 2021's
skeleton, since an `.fmdl` does not record its version and the other Fox versions' skeletons
differ from it only slightly.

On every version, a converted model's Warnings and Infos name what the conversion changed: a
bone folded onto another or its pose guessed, a material's shader guessed, a texture, a flag or
a field the target version has no place for.

**`.glb` and `.gltf` models**

A `.glb`/`.gltf` model in a player folder is not read yet. With no `.fmdl` (PES 2018 to 2021) or
`.model` (PES 2015 to 2017) of its name beside it, `compile` leaves its folder out with the
error `model_gltf_unsupported`, naming it, and does not use the `.model` or `.fmdl` of the other
game beside it instead. Beside one of its name in the game's own format it is ignored.

A `.glb` or `.gltf` model in `Common` (directly in it, and on PES 2015 to 2017 in a subfolder
too) with none of its name in the game's format beside it is left out by itself, the same error
naming it. A folder whose `.common` link names a model of its name is left out with that error.
On PES 2018 to 2021, when that folder is a shared folder, the players linking it are left out
with it. One in a shared `Faces`, `Boots` or `Gloves` folder leaves out that folder and every
player folder linking it, each player reported with `model_gltf_unsupported` naming the shared
file (`Boots/Crocs/boots.glb`): a player without the face, boots or gloves he linked would not
look as he should.

**Custom collars**

A `Collars` folder holds custom collar models, each replacing one of the game's stock collars:
model files (`.fmdl`, `.model`, `.glb` or `.gltf`) directly in the folder, named `collar_` plus
the stock collar's number, with or without leading zeros (`collar_12.fmdl` and
`collar_012.fmdl` both replace collar 12). Any other file there is `file_type_disallowed`.

Both commands check each collar file for the target version:

- A name that is not `collar_<number>`, or a number that is not a stock collar a kit can wear,
  is the error `collar_id_invalid`. The stock collars run from 1 to 101 on PES 2015, to 105 on
  PES 2016, 116 on PES 2017 and 2018, 124 on PES 2019, 127 on PES 2020 and 131 on PES 2021.
- Collars 105 (worn by every FPC kit) and 77 (the referees' marker, see below) are the
  compiler's own, so a file named for either is the error `collar_id_conflict`, naming who
  holds it.
- A `.fmdl` or `.model` collar is then checked as any model is: one that cannot be read is
  `model_broken`, and an error the checks on the model find (a vertex too far from the origin,
  for instance) leaves it out too, while a warning keeps it.

Each of these errors leaves the collar file out, and the rest of the export goes on.

On PES 2018 to 2021, `compile` writes a team's `Collars/collar_<number>.fmdl` as it is in place
of that stock collar. It sets every kit of the team to wear it, as its collar and its winter
collar: the kits the export holds, and for a midcup export also the team's installed kits it
does not send again. This comes after the FPC values, so an FPC team's custom collar wins over
the FPC one. Two exports cannot replace the same collar: the first in export order keeps it, and
the later one's file is the error `collar_id_conflict`, naming the export that holds it. That
file is left out and the later export's kits keep their own collars. An export holds one
collar, so a second collar file of the same export is that error too, naming the export itself.

On PES 2015 to 2017, `compile` writes a team's `Collars/collar_<number>.model` as it is in place
of that stock collar. One posed on a body other than the version's, as PES 2017's own collars
are on PES 2015, is first moved onto it, its material names kept. Every kit of the team wears it
as its collar and winter collar, as above: the kits the export holds, and for a midcup export
the team's installed kits it does not send again, whose kit configs the CPK then carries
changed. The two rules on who keeps a collar are the same.

A `.fmdl` collar compiled for PES 2015 to 2017 is converted to a `.model`, its materials named
as the game's own collars' are: on PES 2017 `uni_collar` (the first) and `uni_shirts` (the
rest), on PES 2015 and 2016 all `uni_shirts`, so the game dresses it with the team's kit as it
does them. No `.mtl` is written for it. A `.model` collar compiled for PES 2018 to 2021 is
converted to a `.fmdl`, with PES 2017's own `uniform.mtl`, which the compiler carries, as its
material set. Its materials (`uni_collar` and `uni_shirts`, the only two a collar may name) take
the game's own collar materials of those names, so the game dresses it with the team's kit as it
does them. One that cannot be converted, either way, is the error `model_conversion_failed`, and
the collar file is left out. A `.glb` or `.gltf` collar is not read yet:
`compile` leaves it out with the error `model_gltf_unsupported`, and the rest of the export
goes on.

**Referees**

A `refs` export compiles like a team's player folders. Each referee folder its `players.txt`
lists is built once and written for every slot it is listed under: slot NN as the face
`referee0NN` with the boots `k99NN` and the gloves `g99NN`. The folder's textures go once into
`common/999/<folder name>/`. A referee's link to a `Boots` or `Gloves` folder makes that folder
the boots or gloves of each of his slots. On PES 2018 to 2021 it is merged with any of his own;
on PES 2015 to 2017 it is written as his slot's folder alone, his own boots and gloves riding in
his face as a team player's do.

A referee's face follows a player's (see "A player with no face model, and the in-game face"
above). A referee with no face of his own gets an empty face folder, so the game shows no head
over a body that brings one. One who should keep the game's referee head holds
`ingame_face.toml`.

A `refs` export's kits, logo, portraits and collars have no referee to go to: each is left out
and reported as the warning `file_not_used`.

The referees go into a CPK of their own, named by the `refs_cpk_name` setting
(`4cc_18_referees.cpk`), never into the teams' CPKs, with `multicpk_mode` on or off. Beside the
referees, it holds the referee kits and the referee appearance file the game needs, the same in
every compile. A file of these can be replaced from the data folder's `templates/referees_fox`
folder, or `templates/referees_prefox` on PES 2015 to 2017 (see `templates` below). On PES 2018
to 2021 each referee kit is also written, as it is in the referees CPK, as its entry in
`UniformParameter.bin` (the team CPK's, or the bins CPK's with `multicpk_mode` on), which the
game reads the kits' values from. So a `refs` export compiled alone writes that CPK too.

A `ref_marker.dds` at the root of the `refs` export, the cup's logo for instance, is shown on
the ground under every referee. On PES 2018 to 2021 it goes into the referees CPK with a flat
square model written as collar 77, and the referee kits are set to wear that collar. On PES
2015 to 2017 it replaces the texture of the prop the game itself shows under the referee
(`parts/referee/incom_bsm.dds` in the referees CPK), and the referee kits keep their collar.
Collar 77 stays the referees' on every version: a team's kit whose collar or winter collar is
77 (which on PES 2018 to 2021 would wear the marker too) is left out with the error
`kit_collar_reserved`, naming the field. A `ref_marker.dds` that cannot be converted is
reported with its texture error and left out, and the referee kits keep their own collar.

The referees CPK is installed into the game together with the teams' CPKs, all of them or
none, or left in the output folder with them, after them. It is written only when the `refs`
export builds something. On PES 2015 to 2017 a compile in which only the `refs` export builds
something, with no file in the `overrides` folder, writes it alone, and the installed team CPK
stays as it was. Since the compile replaces it, the installed referees CPK is not one of the
CPKs that the team colors, kit colors and other files shared by every team are taken from.

A `refs_cpk_name` that names the team CPK (`cpk_name`), or, with `multicpk_mode` on, the
`bins_cpk_name` CPK or one of the numbered `teams_cpk_name` CPKs, letter case aside, stops the
command with exit code 2. `--mode test` and `--mode sideload` write the referees' files with the
others' and have no referees CPK. `--mode sideload` writes the referee kits and appearance file
with them, and `--mode test` does not, since they come from no export.

**Installing the CPK**

`compile` installs the CPK into the game. It copies the CPK into the `download` folder of the
game folder (the `pes_folder_path` setting) and then puts it in the place of the old one, so the
game never finds half of a CPK there, and no copy of it is left in the output folder. Before it
reads any export, it checks that it can install. When it cannot, or when the old CPK cannot be
replaced at the end, it says why with an error (listed in Running from a terminal,
under **Building without installing, and install errors**), leaves the CPK in the output folder
instead, and ends with exit code 1.

**Notes for whoever compiles the cup**

An export may hold a `notes.txt` at its root, a note for whoever compiles the cup. `compile`
gathers the notes of every export it compiles into one file, `teamnotes.txt` in the output
folder, one section per team headed by its name (`--- /co/ ---`, `--- /refs/ ---` for the
referees), in the order of the exports. The note of a skipped export is left out. A compile
with no notes to gather removes an older `teamnotes.txt`, so the file never shows notes of
exports the last compile did not build. A compile that fails before its output is in place, or
writes nothing, leaves it as it was. When `teamnotes.txt` cannot be written, or a previous one
cannot be removed, the error `teamnotes_write_failed` names it, and the CPK is still in place.

**The `overrides` folder**

A folder named `overrides` beside the settings file (the data folder) holds files that
`compile` puts into the CPK as they are, each at its path below that folder (into `livecpk/`
in `--mode sideload`): `overrides/common/etc/TeamColor.bin` becomes `common/etc/TeamColor.bin`
in the CPK. Use it for a file no export provides, or a fixed version of one an export gets
wrong. `compile` reports the note `overrides_active`, naming the folder and how many files it
holds, and writes the CPK even when no export is compiled.

A file in `overrides` wins over the same file from an export or from the compiler (the team
color file, for one). The warning `duplicate_path` names each file replaced that way, and the
rest of that export is still built. A file in `overrides` that cannot be read stops the CPK from
being written, with the line `cpk_write_failed` naming it, and the previous CPK stays as it was.
`check` does not read the folder.

**What `check` prints**

`check` prints one line per finding, giving:

- the export it is about, when there is one;
- how serious it is, and its code;
- where in the export it is, when it is about a folder or file;
- its details in parentheses, when it has any.

The line `Info export_identified (team=/co/, id=714)` tells you
which team the export was recognized as: its name's first word, looked up in the teams list
(`team=referees` for a `refs` export).

**Full and midcup exports**

The second word of an export's name says what the export covers: `Full` or `Midcup`, in any
letter case (`co Full Spring 2026`, `co midcup day 5`). Only the second word counts, so a
`Full` later in the name changes nothing. A team export whose second word is neither is skipped
with the error `export_tag_missing`, naming the export. Rename it `<team> Full …` or
`<team> Midcup …`. A referee export needs no tag.

A full export is the team's whole set, everything it has for the cup, so it replaces the team's
kits in the game's kit list. A kit of a past cup that the export does not hold is no longer
offered, and on PES 2018 to 2021 the team's installed kit configs of kits the export does not
hold are removed (on PES 2015 to 2017 each is a file of its own, which a compile cannot
remove). Every team needs a player kit and a goalkeeper kit, so a full export with no player
kit, or no goalkeeper kit, gets an empty one (`p1` or `g1`), which compiles as the placeholder
kit (`kit_placeholder`). On PES 2018 to 2021 a full export also clears the boots or gloves of
each of its compiled players whose folder has none.

A midcup export brings additions to what is already installed. It adds its kits to those
installed, and what a midcup kit folder does not hold stays as the game has it installed:

- a folder without `config.toml` keeps the installed kit config (the template where there is
  none, or one that cannot be read);
- one holding no `kit` texture keeps the installed textures;
- one holding no usable `colors.txt` keeps the kit's installed menu colors.

**Exports in an old layout**

An export still in the old layout (a root folder named `Kit Configs`, `Kit Textures` or
`Other`) is skipped with the one error `export_layout_old`, naming the folder, and nothing else
is reported about it. Run it through the Export upgrader once. A referee export's player folder
sorted into `face`, `boots`, `gloves` or `common` subfolders, the layout of older referee
exports, is left out with the one error `player_layout_proto`, naming the subfolder, and
nothing else is reported about it. Run the export through the Export upgrader once. In a team
export those names are ordinary subfolders.

**Model and material checks**

Both commands also read every `.fmdl` and `.model` model and every `.mtl` material file of the
export that the compile uses, an archive's included. They report what is wrong or suspicious in
each, one line per file and problem, naming the file and how many faces, vertices or bones are
concerned.

A problem the game cannot live with (a mesh over a hard limit, a face naming a vertex that does
not exist) is an Error. The folder is left out (a file in `Common` is left out alone), unless
`pass_through` is on, which keeps it as it is. A Warning or an Info leaves everything in, but an
`.fmdl` whose every mesh is hidden is itself left out on PES 2015 to 2017
(`model_hidden_dropped`).

A model with a vertex more than 5000 units from the origin lags the game for the whole matchday.
It is reported as `vertex_too_far_from_origin`, and its folder is left out even when
`pass_through` is on (for a model the compiler converts, the part it is made into). So is a
file that cannot be read as a model or a material file at all, reported as `model_broken` or
`mtl_broken`. A player linking a shared folder or `Common` model left out this way is left out
too, with the line `link_target_dropped`.

**Player settings**

Both commands also read each player's `settings.toml`, and his `ingame_face.toml` when he has
one. One that cannot be read (not UTF-8 text, a key it does not know, a value of the wrong type
or outside the range its key allows) is reported as `settings_toml_invalid` or
`ingame_face_toml_invalid`, naming the error. The file is ignored, even with `pass_through` on,
and the player's models are still built. His look is left out of the patch, the other file's
keys included, so the save keeps the look it has for him, while a bad `ingame_face.toml` still
marks the in-game face. The in-game face's keys (`iris_color`, `[face]` and
`[hair]`) are `ingame_face.toml`'s. A key left in `settings.toml` under its old name
(`appearance.iris_color`, `[appearance.face]` or `[appearance.hair]`) is an unknown key there.

**Kits drawn for the other games**

The socks are laid out differently on a kit's main texture in PES 2015 to 2017 and in PES 2018
to 2021, so a kit drawn for one shows its sock design shifted around the leg in the other. An
empty file named `pre-fox` or `fox` in a kit folder says which games the kit's main texture was
drawn for: `pre-fox` for PES 2015 to 2017, `fox` for PES 2018 to 2021. With no such file the
compiler takes the kit as drawn for the game it compiles for. When the file names the other
games, `compile` moves the socks to the layout of the game it compiles for, on the kit's
`kit_mask` (PES 2015 to 2017) or `kit_srm` (PES 2018 to 2021) too. It says so with the note
`kit_layout_converted`, naming both layouts. The shirt, sleeves and shorts are laid out the
same in every version and are not touched.

A number texture (`kit_back`, `kit_chest`, `kit_leg`) made for the other games, its ten digits
in a column for PES 2015 to 2017 or in a row for PES 2018 to 2021, is re-arranged by `compile`
for the game it compiles for. It is told apart by its shape, whatever the `pre-fox` or `fox`
file says. The name texture (`kit_name`) is left as it is.

**Team and kit colors**

A kit folder may hold a `colors.txt` giving the kit's two menu colors, and the export's root a
`colors.txt` giving the team's colors, up to four. Both files hold one color per line, written
`#c11200` or as three numbers from 0 to 255 separated by spaces or commas (`211 74 79`,
`211, 74, 79`), optionally after a label ending in a colon (`Shirt: #c11200`). A kit's file, for
example:

```text
211 74 79
162 62 77
```

Both commands read these files. Each line that does not give exactly one color (two colors on
one line, the way an old Team Note kit entry writes them, a number over 255, a hex color
without its `#`), and each color past the second in a kit's file or the fourth in the root one,
is reported as the warning `color_entry_invalid`, naming the line and the reason. The line is
skipped and the rest of the file is still read.

`compile` writes the team's colors into the game's team color file, which the menus and the
scoreboard show. A color the file does not give keeps the one the team had. A team export with
no root `colors.txt` keeps all the colors the team had, and `compile` says so with the note
`team_colors_missing`.

`compile` also writes each kit's two colors and its icon into the game's kit color file, which
the kit selection menu and the scoreboard show. The icon is the number of the kit's `icon_<N>`
marker, or icon 3 when the kit has none. A `Full` export's kit whose `colors.txt` is missing
or gives fewer than two colors has its colors taken from its main texture, and `compile` says
so with the note `kit_colors_derived`. A `Full` export's kit with no main texture to take
them from (an empty kit folder, or one holding only other textures) gets magenta and black, so
the gap shows in the game's menus, with the warning `kit_colors_missing`. A kit a midcup export
does not hold keeps the colors and icon it had.

When the team color file or the kit color file `compile` starts from has damaged entries (a
team's colors written over the start of its entry, so the game no longer finds that team),
`compile` repairs them and reports the warning `bin_header_repaired`, naming the file and the
teams. Those teams' colors may be wrong until their exports are compiled again.

**Where the color and kit config files start from**

`compile` starts the team color, kit color and kit config files from the ones the game loads:
those of the CPKs your `DpFileList.bin` lists before the CPK being compiled, the nearest first.
It says which CPK each file came from (`bin_source`). A file none of those CPKs holds starts
from the copy built into the compiler, and so does every file when the PES folder has no
`DpFileList.bin` (`dpfilelist_missing`) or the list does not name the CPK being compiled. When
the list itself, a listed CPK, or a file the compile reads in a listed CPK (a bin, a kit config
or the record of the team's shared IDs) cannot be read or is not a valid file of its kind, the
compile stops before any export is read (`installed_bin_unreadable`), so the CPK you had is
kept.

**Textures a model names**

On PES 2018 to 2021, a texture a model names must be found in one of these places:

- the model's folder, where the player's linked shared folders' textures count too (a `./` path
  naming a subfolder, `./textures/skin.dds`, is looked for at that path alone);
- for a path into the team's Common folder, the export's `Common` folder or a CPK your
  `DpFileList.bin` lists before the CPK being compiled (a midcup export can use Common textures
  compiled into an earlier midcup CPK). A CPK listed after it does not count, because removing
  it must not break this one.

Otherwise `compile` reports `fmdl_texture_not_found` as a warning, one line per missing texture
naming the model and the texture, and keeps the part: a mesh naming it shows without it. When
there is no PES folder or no `DpFileList.bin`, or the list does not name the CPK being compiled,
the texture may still be in an installed CPK that could not be checked, so the line is the same
warning.

A model's texture directory names the team's Common as in a `.mtl`: `team_common_folder/`, then
a subfolder of `Common` if any (`team_common_folder/Boots/`). It names the game's own common
textures as `common_folder/`. The long forms work too: `team_folder` or the game's own
`sourceimages` below the game's common folder (`/Assets/pes16/model/character/common/`), so
`team_common_folder/Boots/` in full is
`/Assets/pes16/model/character/common/team_folder/Boots/sourceimages/`. Anything else there,
`000` (the placeholder the community's model templates carry), a team ID, `XXX`, a team's name
or a folder after `common_folder/`, is refused as the error `fmdl_common_path_invalid`, which
leaves the model's folder out. `export-upgrader upgrade` respells an old model's folder in an
old export (a Midcup export, for a model on its own).

A texture whose name starts with `dummy_` is never looked for: the game puts its own in its
place. The same goes for `team_kit` and its family (`team_kit_srm`, and `team_gk_kit` for a
keeper): the modded exe puts the team's kit texture there, and the compiler writes the name the
exe looks for, `dummy_kit`. A model naming `dummy_kit` itself, the old spelling, is refused
(`dummy_kit_name_old`), and `export-upgrader upgrade` respells it in an old export. `check`
does not look for these textures, only `compile` does.

A texture in the game's own kit texture folder
(`/Assets/pes16/model/character/uniform/texture/`) is not looked for either. The modded exe
swaps the files there for every match, so the model would show whichever kit is being worn. Its
path is kept and `compile` reports the warning `fmdl_texture_kit_path`. A part that should
follow the kit uses the `team_kit` textures or a `kitN` texture of its own. A part that should
not uses a texture of the player's folder or of `Common`.

A texture link (`hair.dds.common`) may also name a texture that an earlier CPK (one listed
before the CPK being compiled) holds in the team's Common folder, when the export's `Common`
folder has no `hair.dds`. For these links `check` looks in those CPKs too.

On PES 2015 to 2017, `check` and `compile` both look for the textures a `.mtl` names, and report
their findings the same way. A `./` path must name a texture of the player's folder (his linked
shared folders' textures count too). A path into the team's Common folder
(`team_common_folder/...` or `model/character/uniform/common/team_folder/...`) must name a
texture of `Common` or of a CPK listed before the CPK being compiled, as above. A missing
texture that a mesh uses is the warning `mtl_texture_not_found`. The folder is still compiled,
since the game shows some such faces as they were made, but look at the player in the game. One
that only a material no mesh uses names is an info line, `mtl_texture_unused_missing`. A
`dummy_` name and a path into the game's own folders are not looked for. On PES 2018 to 2021 the
same goes for the `.mtl` of a `.model` the compiler converts (one with no `.fmdl` of its name
beside it). A `.mtl` no such model uses is not read at all.

**The `templates` folder**

A folder named `templates` in the data folder holds files that replace the compiler's built-in
copies of the same name, so a cup can swap one without a new version of the compiler. The
names, spelled exactly as here, are:

- `TeamColor.bin` and `UniColor.bin`: the team color and kit color files a compile starts from
  when no installed CPK has them;
- `UniformParameter18.bin` and `UniformParameter19.bin`: the kit config file a compile starts
  from when no installed CPK has it, for PES 2018 and for PES 2019 to 2021;
- `placeholder_kit.dds`: the checkerboard texture of a placeholder kit;
- `kit_mask.dds`: the mask a kit compiled for PES 2015 to 2017 gets when it has none;
- `body.skl`: the skeleton a boots or hair model gets when its folder has none;
- `face_diff.bin` and `fcl_hair_sim.fclo`: the face file a face gets when its folder has none,
  and the hair simulation file a PES 2018 to 2021 face gets when its folder has none;
- `dummy.model` and `dummy.mtl`: the invisible stand-in model and its material a PES 2015 to
  2017 face gets when its `face.xml` lists no `face_neck`;
- `DpFileList.bin`: the cup's official list, which a compile compares the game's with and
  `upgrade-dpfl` installs;
- `placeholder.cpk`: the empty CPK `upgrade-dpfl` writes for a CPK of the list that is not in
  the `download` folder, and `compile` writes as every unused `teams` slot with `multicpk_mode`
  on;
- `env.dds`: the environment map a PES 2015 to 2017 compile gives a converted metal material
  that names none;
- `uniform.mtl`: the stock material set a `.model` collar is read with.

Its folder `referees_fox` holds files that replace those of the referee kits and appearance file
a PES 2018 to 2021 referees CPK holds, and its folder `referees_prefox` those a PES 2015 to 2017
referees CPK holds. A file there at the path it has in the CPK, spelled exactly, replaces that
one file (for example
`templates/referees_fox/common/character0/model/character/appearance/RefereeAppearance.bin`).
Any other file in the folder is ignored.

`compile` and `upgrade-dpfl` name each file they used with the note `template_override_active`.
When they cannot read one of these files, or one of the four kit and color files or
`DpFileList.bin` is not a valid file of its kind, the command stops before it does anything
else (`template_override_unreadable`), so the CPK you had is kept.

**FPC teams**

An FPC player's body is hidden only when every kit config of the team, the goalkeeper kit's
included, carries the FPC values (shirt model 176, shorts model 16, collar 105, winter collar
105). So when any player folder of an export holds the marker `fpc_on`, `compile` builds every
kit config the export supplies with these values, and says so with the note
`kit_config_fpc_adjusted` for each `config.toml` that lacked them (your file is not changed). A
kit without a `config.toml` gets them anyway. A midcup export with `fpc_on` also gives these
values to the team's installed kit configs of the kits the export does not hold but the game
lists for the team, and names each kit it changed with the same note. A kit the game lists
with no installed config to change, or one that cannot be read, is reported as the warning
`kit_config_fpc_unpatched`, naming the kit. Send that kit in an export.

A midcup export's collar is given to those kits in the same way, after the FPC values. A kit the
game lists with no installed config to wear it, or one that cannot be read, is reported as the
warning `kit_config_collar_unpatched`, naming the kit, unless `kit_config_fpc_unpatched` has
named it already. That kit keeps its own collar until you send it in an export.

The compiler never removes FPC values from a kit config. An export without `fpc_on` has its
configs built as they are, FPC values or not, and taking a team off FPC is an edit you make in
the configs yourself.

**Kit config values the game ignores or cannot hold**

A kit config value the chosen PES version cannot hold (a name position `y` over 33 before PES
2021 or over 39 on PES 2021, or a shirt pattern of 12 or 13 on PES 2015) is lowered to one the
version can hold when the kit is built. Both commands report it as the warning
`kit_config_version_clamped`, naming the field, the value and the maximum. `compile` also
lowers such a value in an installed config it changes for a kit the export does not hold (the
FPC values or the collar above), and reports it the same way, naming the kit. The same `y` puts
the name at the same height on every version, so a config needs no change to move between them.

A kit config that asks for cut-out short sleeves, undershirt-only long sleeves or the tight fit
on a shirt model other than 144 or 160 is reported by both commands as the warning
`kit_config_option_ignored`, naming the option and the model. The config is built as written,
and the game ignores the option on that model. On a team whose kit-FPC status is on, the FPC
values set the shirt model to 176, so a config written for model 144 or 160 with one of these
options is reported with model 176, the model it is built with.
