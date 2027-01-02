// The build's help for the drafts' help window and log lines, never edited by hand:
// `just draft-help` writes it again; a test in `studio` fails while it differs from the build's.
const BUILD_HELP = {
  "chapters": [
    {
      "id": "setting-up",
      "messages": [],
      "title": "Setting up",
      "topics": [
        {
          "body": "There is no installer. The folder you unpacked the program into is its home, so move it, copy\nit or delete it as one piece.\n",
          "slug": "install",
          "title": "Installing"
        }
      ]
    },
    {
      "id": "first-run",
      "messages": [],
      "title": "First run and data location",
      "topics": [
        {
          "body": "Your settings and data are in the `data/` folder beside `UTW.exe` when it holds a\n`settings.toml` file. Otherwise they are in your user folder:\n`%APPDATA%\\unlimited-tool-works` on Windows, `~/.config/unlimited-tool-works` on Linux.\n",
          "slug": "data-location",
          "title": "Choosing the data location"
        }
      ]
    },
    {
      "id": "updates",
      "messages": [],
      "title": "Updates",
      "topics": [
        {
          "body": "The program looks for new versions when it starts and while it stays open, and offers the\nnewest in the status bar. `Check for updates` in the settings turns this off. Commands typed in a\nterminal only mention a new version: start the program to install it.\n\n**Going back to the version you had**\n\nIf the new version does not work for you, close the program, then copy the\nprogram file (`UTW.exe` on Windows, `utw` on Linux) from the `old` folder over\nthe one in the program's folder. Only the version the last update replaced is\nkept there. The program will offer the new version again: `Skip this version`\nin the offer keeps it from doing so until a newer one is out.\n",
          "slug": "updating",
          "title": "Updating the program"
        }
      ]
    },
    {
      "id": "reporting",
      "messages": [],
      "title": "Reporting a problem",
      "topics": [
        {
          "body": "For now **Report a problem** records what you do in the Save editor alone.\n\nUTW also keeps a record of the five sessions before the current one, with the saves opened\nand written in them, in its data location; no setting turns this off. They leave your PC only when you post\na report saved with **Include earlier sessions** ticked.\n",
          "slug": "report",
          "title": "Report a problem"
        }
      ]
    },
    {
      "id": "whats-new",
      "messages": [],
      "title": "What's new",
      "topics": []
    },
    {
      "id": "compiler",
      "messages": [
        {
          "code": "export_extract_failed",
          "effect": "The export is not compiled. Repack the archive, or unpack it into a folder.",
          "severity": "Error",
          "when": "The archive (`.zip` or `.7z`) cannot be opened, or a path inside it is unusable: it leads outside the archive, or two names differ only in letter case or Unicode form."
        },
        {
          "code": "no_exports_found",
          "effect": "Nothing is checked or compiled.",
          "severity": "Warning",
          "when": "The exports folder holds no export folder, `.zip` or `.7z` (a fresh install's empty `exports/` reports this until you fill it)."
        },
        {
          "code": "export_disabled",
          "effect": "The export is not compiled, and it does not count as a second export of its team or as a second `refs` export.",
          "severity": "Info",
          "when": "The export's root holds a `NO_USE` or `NO_USE.txt` marker file."
        },
        {
          "code": "export_upgrade_unfinished",
          "effect": "It is not compiled. Remove it, then upgrade the old export again.",
          "severity": "Warning",
          "when": "A folder whose name ends in `.upgrading` was left behind by an Export upgrader run that did not finish."
        },
        {
          "code": "export_identified",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "The export was recognized as a team or the referees."
        },
        {
          "code": "export_balls_skipped",
          "effect": "The export is not compiled.",
          "severity": "Info",
          "when": "The export's name starts with `balls`, so it is a balls export, and those belong to the Balls compiler."
        },
        {
          "code": "multiple_ref_exports",
          "effect": "None of them is compiled. Disable or remove all but one.",
          "severity": "Error",
          "when": "More than one `refs` export is among the exports (one marked `NO_USE` does not count)."
        },
        {
          "code": "duplicate_aesthetics_export",
          "effect": "None of them is compiled, but the other teams still are. Remove the one that should not be used, or disable it with a `NO_USE` file.",
          "severity": "Error",
          "when": "Two or more exports resolve to the same team. Exports already left out do not count."
        },
        {
          "code": "color_entry_invalid",
          "effect": "The line is ignored, but the rest of the file is still read.",
          "severity": "Warning",
          "when": "A line of a `colors.txt` does not hold exactly one color (two colors on one line, the old Team Note kit entry among them), or a valid color sits past the most the file holds, which is two for a kit and four for the team."
        },
        {
          "code": "team_colors_missing",
          "effect": "The team keeps the colors it has installed.",
          "severity": "Info",
          "when": "The export's root has no `colors.txt` (it is optional)."
        },
        {
          "code": "kit_config_generated",
          "effect": "The template config, which carries the FPC values, is written for the kit.",
          "severity": "Info",
          "when": "A kit has no `config.toml` and no installed one to keep. `Full` exports never keep an installed config, and `Midcup` exports keep the installed one wherever the slot has one that can be read."
        },
        {
          "code": "kit_config_invalid",
          "effect": "The kit is left out, even with `pass_through` on.",
          "severity": "Error",
          "when": "A kit's `config.toml` is not UTF-8 text, or it cannot be read as a kit config: it is not TOML, a value has the wrong type, a number is below 0 or above 255, a text value is not one its key accepts, it names a key or table the kit config format does not define, or a key that must be a table holds something else."
        },
        {
          "code": "kit_config_version_clamped",
          "effect": "When the config is written, the value is changed to one the game version can hold.",
          "severity": "Warning",
          "when": "A kit config value is too large for its field (a name `y` over 63), or a PES 2015 compile meets a shirt pattern of 12 or more, which PES 2015 lacks. The value comes from the kit's `config.toml` or from an installed config."
        },
        {
          "code": "kit_config_option_ignored",
          "effect": "The config is built as written and the game ignores the option.",
          "severity": "Warning",
          "when": "A kit's `config.toml` asks for cut-out short sleeves, undershirt-only long sleeves or the tight fit, which only shirt models 144 and 160 take. With `fpc_on` the shirt model is 176."
        },
        {
          "code": "kit_config_fpc_adjusted",
          "effect": "The FPC values are written into the built config. Your file is not changed, and a compile never removes them.",
          "severity": "Info",
          "when": "A player folder carries `fpc_on`, and a kit config lacks the FPC values: one the export supplies (the goalkeeper kit's included) or, with a `Midcup` export, the installed one in place of a kit config that the export does not supply."
        },
        {
          "code": "kit_config_fpc_unpatched",
          "effect": "The kit is left as it is. Send it in an export to give it the FPC values.",
          "severity": "Warning",
          "when": "A player folder carries `fpc_on`, and a kit the game lists for the team is not in the `Midcup` export and either has no installed config to patch or has one that cannot be read."
        },
        {
          "code": "kit_config_collar_unpatched",
          "effect": "The kit keeps its own collar. Send it in an export to give it the new one.",
          "severity": "Warning",
          "when": "The export brings a collar, and a kit the game lists for the team is not in the `Midcup` export and has no installed config to carry it, or one that cannot be read (`kit_config_fpc_unpatched` has not named it)."
        },
        {
          "code": "kit_placeholder",
          "effect": "The bundled checkerboard stands in as its main texture, with the template config unless one is supplied. Its menu colors come from its `colors.txt`, or are magenta and black without a usable one (`kit_colors_missing`).",
          "severity": "Info",
          "when": "A `Full` export's kit has no `kit` texture, its own or `all/`'s (an empty kit folder included). `Midcup` kits without a `kit` texture keep the installed textures."
        },
        {
          "code": "kit_texture_not_used",
          "effect": "The file is left out and the rest of the kit is built. One map is never converted into the other.",
          "severity": "Info",
          "when": "A kit holds a texture the version compiled for does not read: a `kit_mask` for PES 2018 to 2021, a `kit_srm` for PES 2015 to 2017, or a `kit` name outside the ones the compiler builds."
        },
        {
          "code": "kit_colors_derived",
          "effect": "The kit's menu colors are taken from its main texture.",
          "severity": "Info",
          "when": "A `Full` export's kit has no `colors.txt`, or one with fewer than two valid colors. `Midcup` kits without a usable `colors.txt` are not reported and keep their installed colors."
        },
        {
          "code": "kit_colors_missing",
          "effect": "Magenta and black are written, so the gap shows in the game's menus. Give the kit a `colors.txt`, or a `kit` texture if it has none.",
          "severity": "Warning",
          "when": "A `Full` export's kit has no usable `colors.txt`, and its main texture is missing or shows a transparent shirt. Placeholder kits without a `colors.txt` are always such kits."
        },
        {
          "code": "kit_layout_converted",
          "effect": "The sock parts of `kit`, and of its `kit_mask` or `kit_srm`, are moved to the layout of the version compiled for.",
          "severity": "Info",
          "when": "The kit's layout marker says its textures were drawn for PES 2015 to 2017 (`pre-fox`) or PES 2018 to 2021 (`fox`), and the compile is for the other group."
        },
        {
          "code": "collar_id_invalid",
          "effect": "The file is left out.",
          "severity": "Error",
          "when": "A `Collars/` file's name is not `collar_` plus the number of a stock collar a kit can wear: 1 to 101 on PES 2015, to 105 on PES 2016, 116 on PES 2017 and 2018, 124 on PES 2019, 127 on PES 2020 and 131 on PES 2021."
        },
        {
          "code": "collar_id_conflict",
          "effect": "The file is left out. Keep one collar in the export, with a number nobody else uses.",
          "severity": "Error",
          "when": "The export brings another collar already, or the collar's number is taken: by another team's export, or by the compiler, which keeps 105."
        },
        {
          "code": "logo_fit_applied",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "A logo image was not square and was made square (fitted inside a square, unless the name ends in `_crop` or `_stretch`)."
        },
        {
          "code": "logo_upscaled",
          "effect": "It is built enlarged, and will look less sharp.",
          "severity": "Warning",
          "when": "A logo image is smaller than the size it is made into (512 pixels square for the main logo, 128 for `logo_small`), measured on its long side for `fit` and its short side for `crop` and `stretch`."
        },
        {
          "code": "boots_id_pool_exhausted",
          "effect": "The export is not compiled.",
          "severity": "Error",
          "when": "More shared `Boots/` folders need a shared ID than the team's block of 17 IDs has free (a `Midcup` export can run out when the installed CPKs already spend some, but a `Full` export cannot)."
        },
        {
          "code": "gloves_id_pool_exhausted",
          "effect": "The export is not compiled.",
          "severity": "Error",
          "when": "More shared `Gloves/` folders need a shared ID than the team's block of 17 IDs has free (a `Midcup` export can run out when the installed CPKs already spend some, but a `Full` export cannot)."
        },
        {
          "code": "shared_ids_unrecorded",
          "effect": "Its folders are numbered alphabetically, as a `Full` export's are, and may take IDs an installed CPK gives other folders.",
          "severity": "Warning",
          "when": "A `Midcup` export holds shared `Boots/` or `Gloves/` folders that take a shared ID, and no installed CPK the compile builds on records the team's shared IDs."
        },
        {
          "code": "portrait_conflict",
          "effect": "The export is not compiled, because the compiler cannot tell which portrait is meant. Remove one, or make them the same file.",
          "severity": "Error",
          "when": "A player has a portrait in his folder and a different one for his slot in `Portraits/` (two identical files count as one)."
        },
        {
          "code": "link_combined",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "A player's link builds the shared folder's models into his own. Face links always do, and boots and gloves links do when he has models for the same part (on PES 2015 to 2017, only in a folder with `ingame_face.toml` or a `.copy` link)."
        },
        {
          "code": "settings_toml_invalid",
          "effect": "The file is ignored. The save keeps the look it has for him, whatever his `ingame_face.toml` says, and his boots and gloves IDs, unless a model or a link of his gives one. His models still build.",
          "severity": "Error",
          "when": "A player's `settings.toml` cannot be read. The in-game face's keys (`iris_color`, `[face]` and `[hair]`) belong in `ingame_face.toml`."
        },
        {
          "code": "ingame_face_toml_invalid",
          "effect": "Its keys are ignored. The save keeps the look it has for him, whatever his `settings.toml` says, and his boots and gloves IDs, unless a model or a link of his gives one. He still gets the in-game face.",
          "severity": "Error",
          "when": "A player's `ingame_face.toml` cannot be read."
        },
        {
          "code": "settings_model_id_conflict",
          "effect": "The compiler's ID wins and the key is ignored.",
          "severity": "Warning",
          "when": "In team exports, a `settings.toml` sets `boots_id` or `gloves_id` for a part whose ID the compiler assigns on its own (from the folder's own models or a link file)."
        },
        {
          "code": "settings_value_out_of_range",
          "effect": "The key's default is written in its place (a face type of 0, the template's motion, `light` for a skin colour the version lacks).",
          "severity": "Warning",
          "when": "A `settings.toml` or `ingame_face.toml` value is inside its key's widest range but outside the range of the version compiled for."
        },
        {
          "code": "settings_toml_name_shared",
          "effect": "The name, if it fits the version (`settings_name_invalid`), is written for every one of those players.",
          "severity": "Warning",
          "when": "A folder of an export marked `write_names` maps to more than one player, and its `settings.toml` gives `name` or `shirt_name`."
        },
        {
          "code": "settings_name_invalid",
          "effect": "It is not written, so the name already in the save is kept.",
          "severity": "Warning",
          "when": "A `name` or `shirt_name` in a `settings.toml` does not fit the version's field or character set."
        },
        {
          "code": "fpc_strip_conflict",
          "effect": "The preset's value wins and the file's key is ignored.",
          "severity": "Warning",
          "when": "A `settings.toml` sets a key the folder's `fpc_on` or `fpc_off` preset also sets, to another value (for `skin_color`, a custom skin where the preset sets a preset one). `boots_id` and `gloves_id` are checked separately."
        },
        {
          "code": "fpc_inners_break_hiding",
          "effect": "It is written as authored. Take the inners off, or drop `fpc_on`, if the hiding should hold.",
          "severity": "Warning",
          "when": "A player whose folder carries `fpc_on` wears inners under a hidden body, which breaks the hiding."
        },
        {
          "code": "fpc_undershorts_break_hiding",
          "effect": "It is written as authored. Take the undershorts off, or drop `fpc_on`, if the hiding should hold.",
          "severity": "Warning",
          "when": "A player whose folder carries `fpc_on` wears undershorts under a hidden body, which breaks the hiding."
        },
        {
          "code": "fpc_taping_shows_pieces",
          "effect": "It is written as authored. Some custom setups do this on purpose. If yours does not, take the taping off.",
          "severity": "Info",
          "when": "A player whose folder carries `fpc_on` wears wrist or ankle taping, which shows pieces of the hidden body."
        },
        {
          "code": "fpc_gloves_checkbox_winter_gloves",
          "effect": "It is written as authored, so the player wears winter gloves in winter conditions.",
          "severity": "Warning",
          "when": "The gloves checkbox is on with gloves ID 0 (the ID `settings.toml` resolves to), on any player, whatever the FPC marker. `Midcup` players who keep their installed row are not checked."
        },
        {
          "code": "fmdl_fcl_hair_fallback",
          "effect": "Nothing to do. Name a model as boots or gloves when it is one.",
          "severity": "Info",
          "when": "In PES 2018 to 2021, a model whose name says nothing about what it is (`torso.fmdl`) is taken for face content and merged into the face's `fcl_hair.fmdl`."
        },
        {
          "code": "model_name_type_misplaced",
          "effect": "The model is shown as hair. Rename it, and any `.common` link to it, to end with `boots`, `glove_l`, `glove_r`, `handL` or `handR` (`new_boots.fmdl`).",
          "severity": "Warning",
          "when": "In PES 2018 to 2021, a model's name says that it is boots, or a left or right glove or hand, but not at its end (`boots2.fmdl`, `glove_l (1).fmdl`), so the model is taken for face content and merged into the face's `fcl_hair.fmdl`."
        },
        {
          "code": "fmdl_merged",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "In PES 2018 to 2021, several models resolved to the same name and were merged into one, in file-name order."
        },
        {
          "code": "model_merged",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "In PES 2015 to 2017, several `.model` files were merged into one `boots.model` and its `.mtl` (a shared `Boots/` folder holding several, the boots parts of a player with `ingame_face.toml` or a `.copy` link, or a combined boots link's model)."
        },
        {
          "code": "model_merge_flags_conflict",
          "effect": "That part of a player's folder, or the whole shared folder, is left out, as for `merge_material_conflict`. Drop all but one of the files being merged.",
          "severity": "Error",
          "when": "In PES 2015 to 2017, `.model` files being merged carry different header `flags`, whose meaning is unknown, so there is no rule to combine them."
        },
        {
          "code": "model_hand_split",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "A face model's vertices are weighted to the hand bones (`skh_`), so its hands were cut off at the wrist into the player's gloves (into `face.xml` entries of their own on PES 2015 to 2017). In PES 2018 to 2021 this is also done to a `.model` named as gloves that holds the player's arms or knees too: its hands stay his gloves and the rest is added to his face, because a glove in these games moves with the bones of the hand and forearm alone."
        },
        {
          "code": "merge_material_conflict",
          "effect": "In a player's folder, that part (face, boots or gloves) is left out, but the rest still builds, so the player is built incomplete. Shared folders are left out whole. Treat the folder as broken until the materials agree.",
          "severity": "Error",
          "when": "Models merged into one define a material of the same name differently. In PES 2018 to 2021 this happens between `.fmdl` files only, since the materials of `.model` files are renamed instead."
        },
        {
          "code": "skl_merge_conflict",
          "effect": "That part of a player's folder, or the whole shared folder, is left out, as for `merge_material_conflict`. If the cause is the `.skl` of such a `.model`, remove it, and the compiler uses its own.",
          "severity": "Error",
          "when": "Models merged into one disagree on their skeleton (a bone differs, or their `.skl` files do). Also a `.model` compiled for PES 2018 to 2021 whose `.skl` is not the one the compiler makes from the model's own bones."
        },
        {
          "code": "skl_no_slot",
          "effect": "The `.skl` is ignored, but the model is still built.",
          "severity": "Warning",
          "when": "In PES 2018 to 2021, a `.skl` pairs with a `face_high`, `hair_high` or `oral` model, and none of those has a skeleton slot (the `.skl` a `.common` link brings counts too)."
        },
        {
          "code": "face_file_not_used",
          "effect": "The file is not read.",
          "severity": "Info",
          "when": "A face file (`face_diff.bin`, `face_diff.xml`, `fcl_hair_sim.fclo` or `face.xml`) sits in a folder that builds no face."
        },
        {
          "code": "file_not_used",
          "effect": "The file is not read and left out of the compile.",
          "severity": "Warning",
          "when": "A file sits where the folder allows it, but nothing reads it: a `.txt` note, a `.skl` named after no model, or a `refs` export's kits, for instance."
        },
        {
          "code": "shared_folder_no_model",
          "effect": "It is not built and the player wears the game's own. Put a model of the folder's kind in it. If the player has his own model for that part, the folder is a texture source for it.",
          "severity": "Warning",
          "when": "A shared `Boots/` or `Gloves/` folder holds no model of its kind (textures only, or nothing, not even a `.common` link to one on PES 2018 to 2021), and a player links it without a model of his own for that part, so there is nothing to load."
        },
        {
          "code": "kit_variant_missing",
          "effect": "The lowest variant fills the gap. It is copied under the missing number's name on PES 2015 to 2017 (for a model set, the files the lowest variant's entries name), and written once as `pants_kitN` on PES 2018 to 2021.",
          "severity": "Warning",
          "when": "A texture variant set (`pants_kit1`, `pants_kit3`), or on PES 2015 to 2017 a folder's own model set that a `face.xml` lists, has no variant for a kit number the export defines and no `kitF` file to fall back on. On PES 2018 to 2021 a file named `pants_kitN` counts as one too."
        },
        {
          "code": "kit_variant_model_left_out",
          "effect": "The set's `kitF` is used, or its lowest variant when it has none, and the other variants are left out. Variants made for the other group of games (PES 2015 to 2017 or PES 2018 to 2021) are converted.",
          "severity": "Warning",
          "when": "A model has a file per kit (`pants_kit1`, `pants_kit2`) where the game cannot switch models with the kit. On PES 2018 to 2021 that is everywhere, and on PES 2015 to 2017 it is in a shared `Boots/` or `Gloves/` folder, or beside `ingame_face.toml` or a `.copy` link. On PES 2018 to 2021 the files can also be in `Common/`, where a `.common` link or the `face.xml` of the folder names them as `pants_kitN`."
        },
        {
          "code": "kit_variant_mtl_differs",
          "effect": "The model is packed, but the game finds no `.mtl` for that kit. Give the `.mtl` the name the entry implies.",
          "severity": "Warning",
          "when": "In PES 2015 to 2017, a per-kit model variant's `.mtl` is not the one its set's `face.xml` entry implies for its kit number."
        },
        {
          "code": "xml_face_neck_added",
          "effect": "The invisible stand-in model and its `.mtl` are added.",
          "severity": "Info",
          "when": "In PES 2015 to 2017, a face's `face.xml` has no `face_neck` entry (a generated one or a member's own, but not a blank face's)."
        },
        {
          "code": "xml_uniform_pes15",
          "effect": "It is rewritten for PES 2015.",
          "severity": "Info",
          "when": "When compiling for PES 2015, a face's `face.xml` (a generated one or a member's own) uses `type=\"uniform\"`, which PES 2015 names `uniform_sub`."
        },
        {
          "code": "face_diff_invalid",
          "effect": "The folder is left out. The line's `reason` says what is wrong.",
          "severity": "Error",
          "when": "A `face_diff.bin`, a `face_diff.xml` or, in PES 2015 to 2017, the `<dif>` of a member's own `face.xml` holds no face diff the game can read. The last two hold it as base64 text."
        },
        {
          "code": "xml_dif_conflict",
          "effect": "The folder is left out. Keep one source of the face diff.",
          "severity": "Error",
          "when": "The folder gives its face diff twice. It holds both `face_diff.bin` and `face_diff.xml`, or, in PES 2015 to 2017, its `face.xml` holds a `<dif>` beside a `face_diff.xml` (a `<dif>` beside a `face_diff.bin` is no conflict, since each game reads its own)."
        },
        {
          "code": "xml_broken",
          "effect": "The folder is left out.",
          "severity": "Error",
          "when": "A `face.xml` does not parse as XML."
        },
        {
          "code": "mtl_texture_not_found",
          "effect": "The folder is still built, because the game still loads a face with a missing texture. Check the player in the game.",
          "severity": "Warning",
          "when": "A material a mesh uses names a texture that is not in the folder, nor, for a path into the team's Common, in `Common/` or an earlier CPK. In PES 2018 to 2021, a model linked from `Common/` also finds its textures there without such a path, but the folder's own models don't, even when both use the same `.mtl`. `Faces/` folders can leave a texture to the players who link them, if every one of those players has it."
        },
        {
          "code": "mtl_texture_unused_missing",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "A `.mtl` names a texture nobody supplies, but only on materials that no mesh uses."
        },
        {
          "code": "mtl_common_path_invalid",
          "effect": "The `.mtl`'s folder is left out. `.mtl` files in `Common/` are left out alone on PES 2015 to 2017, while on PES 2018 to 2021 the folders that use them are left out instead. Write the team's Common as `team_common_folder/`. Exports upgraded before 0.0.2 need upgrading again, from the original old exports.",
          "severity": "Error",
          "when": "A `.mtl` names a texture by a path into the common folder that starts with `common/` or `Common/`, has a folder after `common_folder/` (even `common_folder/team_folder/`), or has a folder other than `team_folder` after `model/character/uniform/common/` (a team ID, `XXX` or a team's name, for instance)."
        },
        {
          "code": "xml_root_tag_invalid",
          "effect": "The folder is left out.",
          "severity": "Error",
          "when": "A member's `face.xml` root element is not `<config>`."
        },
        {
          "code": "xml_model_type_missing",
          "effect": "The folder is left out.",
          "severity": "Error",
          "when": "A `<model>` of a member's `face.xml` has no `type`."
        },
        {
          "code": "xml_model_path_missing",
          "effect": "The folder is left out.",
          "severity": "Error",
          "when": "A `<model>` of a member's `face.xml` has no `path`."
        },
        {
          "code": "xml_model_not_found",
          "effect": "The folder is left out.",
          "severity": "Error",
          "when": "A `path` or `material` of a member's `face.xml` names a file the export does not hold, through a `./` or a Common path."
        },
        {
          "code": "model_mtl_not_found",
          "effect": "The folder is left out. Put the `.mtl` that defines the model's materials beside it, with the same name, or fix the one that was left out.",
          "severity": "Error",
          "when": "No `.mtl` was found for a `.model`, or the one it uses was left out for an Error of its own."
        },
        {
          "code": "xml_common_path_invalid",
          "effect": "The folder is left out. Write the team's Common as `team_common_folder/`. Exports upgraded before 0.0.2 need upgrading again, from the original old exports.",
          "severity": "Error",
          "when": "A `path` or `material` of a member's `face.xml` goes into the common folder but starts with `common/` or `Common/`, has a folder after `common_folder/` (even `common_folder/team_folder/`), or has a folder other than `team_folder` after `model/character/uniform/common/` (a team ID, `XXX` or a team's name, for instance)."
        },
        {
          "code": "xml_oral_prefix_missing",
          "effect": "The folder is left out. Rename the model with one of those prefixes.",
          "severity": "Error",
          "when": "In PES 2016, a model a member's `face.xml` names has a file name that starts with none of `face_high_`, `hair_high_` or `oral_`, one of which the game needs to load it."
        },
        {
          "code": "xml_element_unknown",
          "effect": "Kept as written, but the compiler cannot vouch for it.",
          "severity": "Warning",
          "when": "In PES 2015 to 2017, a member's `face.xml` holds a child of `<config>` other than `<model>` or `<dif>`."
        },
        {
          "code": "xml_attribute_unknown",
          "effect": "Kept as written, but the compiler cannot vouch for it.",
          "severity": "Warning",
          "when": "In PES 2015 to 2017, a `<model>` of a member's `face.xml` carries an attribute other than `level`, `type`, `path`, `material` or `ratio`."
        },
        {
          "code": "xml_type_unknown",
          "effect": "Kept as written, but the compiler cannot vouch for it.",
          "severity": "Warning",
          "when": "In PES 2015 to 2017, a `type` of a member's `face.xml` is one the compiler does not know."
        },
        {
          "code": "xml_level_lod",
          "effect": "In PES 2015 to 2017, the entry is kept as written. In PES 2018 to 2021, which would show it at every distance, the model is left out unless another entry names it at level 0. `hair_high_win32.model` is kept either way.",
          "severity": "Info",
          "when": "A member's `face.xml` gives a model a `level` (its level of detail) other than 0. This is uncommon but known to work: PES 2017 doesn't show such a model up close."
        },
        {
          "code": "xml_ratio_invalid",
          "effect": "Kept as written.",
          "severity": "Warning",
          "when": "In PES 2015 to 2017, a `ratio` of a member's `face.xml` is not a number."
        },
        {
          "code": "xml_path_unchecked",
          "effect": "Kept as written, but a `common_folder/` path is written out in full (`model/character/uniform/common/`).",
          "severity": "Warning",
          "when": "In PES 2015 to 2017, a `path` or `material` of a member's `face.xml` is in a form the compiler cannot resolve (a game path such as `model/character/face/common/`), so the compiler does not check that it exists."
        },
        {
          "code": "xml_face_neck_multiple",
          "effect": "Kept as written.",
          "severity": "Warning",
          "when": "In PES 2015 to 2017, a member's `face.xml` has more than one `face_neck` entry."
        },
        {
          "code": "xml_model_unlisted",
          "effect": "The file is not packed and not checked. A `.mtl` that no entry names is skipped the same way. The exception is the hair: `hair_high_win32.model`, `hair_d_win32.model` and `hair.mtl` are used whether or not the xml lists them, because PES 2015 to 2017 load them by name. PES 2018 to 2021 have no use for `hair_d_win32.model`, so it is always left out there, with no message.",
          "severity": "Warning",
          "when": "A `.model` sits in a folder whose own `face.xml` does not list it (a reference to a per-kit set names every variant of the set), the hair the game loads by name aside."
        },
        {
          "code": "xml_ignored_fox",
          "effect": "The xml is ignored, and the folder's models compile as they would without it.",
          "severity": "Info",
          "when": "In PES 2018 to 2021, which do not read a `face.xml` themselves, a folder holds one that the compiler has no use for: the folder has no `.model` to compile, it is a shared `Boots/` or `Gloves/` folder, or its player wears an in-game face or a copy of another player's (`ingame_face.toml` or a `.copy` file)."
        },
        {
          "code": "xml_ignored_shared",
          "effect": "The xml is ignored and not checked, and the folder's models are read as they would be without it.",
          "severity": "Info",
          "when": "In PES 2015 to 2017, a shared `Boots/` or `Gloves/` folder holds a `face.xml`, which its output (one model, one `glove.xml`) does not use."
        },
        {
          "code": "xml_shared_face_conflict",
          "effect": "The player folder is left out, even with `pass_through` on. Remove the player folder's `face.xml`, or its link to `Faces/`.",
          "severity": "Error",
          "when": "In PES 2015 to 2017, a player folder holding a `face.xml` links a `Faces/` folder, whether or not that folder holds one, because a face takes one xml."
        },
        {
          "code": "shared_texture_conflict",
          "effect": "The player folder is left out. Make the copies identical, which packs them once, or put the texture at the same path in the player's own folder, whose copy wins.",
          "severity": "Error",
          "when": "Two shared folders a player combines hold different textures at the same path inside them, whatever the case or extension of the file (`jessie/Skin.dds` and `jessie/skin.png` are one path). Two identical images still count as different when their `_mip` files or their `_mips_alpha` lists differ, and a `.common` link always counts as different from a file."
        },
        {
          "code": "shared_texture_overridden",
          "effect": "The player's own is the one every model of his names, and the shared folder's copy is left out.",
          "severity": "Info",
          "when": "A texture the player's own folder holds, as a file or a texture `.common` link, is also held by a shared folder he combines, and either the two differ or one of them is a link (two links naming the same `Common/` texture report nothing)."
        },
        {
          "code": "texture_too_small",
          "effect": "It is left out, and where it sits decides what goes with it: a texture in a model folder or a kit folder takes the folder with it, while a `Common/` file, a portrait or the referee marker is left out alone.",
          "severity": "Error",
          "when": "A texture has a side under 4 pixels, smaller than one compression block."
        },
        {
          "code": "texture_not_pow2",
          "effect": "It is left out, as for `texture_too_small`.",
          "severity": "Error",
          "when": "On PES 2018 to 2021, neither the width nor the height of a texture is a power of two (256, 512, 1024), unless it is a `.dds` or `.ftex` that has no mip levels and gets none from a `_mip` file or a `_mips_alpha` list. Portraits need both, on every version."
        },
        {
          "code": "texture_not_div4",
          "effect": "It is left out, as for `texture_too_small`, even with `pass_through` on.",
          "severity": "Error",
          "when": "In PES 2015 to 2017, a texture's width or height is not a multiple of 4. A `.dds` or `.ftex` stored uncompressed can have any size, unless it is a normal map."
        },
        {
          "code": "kit_texture_too_big",
          "effect": "The kit is left out.",
          "severity": "Error",
          "when": "In PES 2015 to 2017, a kit's main `kit` texture, its own or `all/`'s, is wider or taller than 2048 pixels, or has a side that is not a power of two."
        },
        {
          "code": "texture_type_mismatch",
          "effect": "It is left out, as for `texture_too_small`, even with `pass_through` on.",
          "severity": "Error",
          "when": "A texture's bytes open with the signature of a format other than its extension's (a PNG renamed `skin.dds`, not resaved)."
        },
        {
          "code": "texture_unreadable",
          "effect": "It is left out, as for `texture_too_small`, even with `pass_through` on.",
          "severity": "Error",
          "when": "A texture's header cannot be read at all, neither as the format its name declares nor as any other (not a texture, or one whose header is damaged or cut short)."
        },
        {
          "code": "texture_codec_unsupported",
          "effect": "It is left out, as for `texture_too_small`, even with `pass_through` on. Resave it in a format the compiler reads.",
          "severity": "Error",
          "when": "A texture is in a codec the compiler does not read, or is a kind of `.dds` it does not read (a signed block format, a volume, an array, a paletted `.dds`, a bad header)."
        },
        {
          "code": "texture_mip_invalid",
          "effect": "It is left out, as for `texture_too_small`.",
          "severity": "Error",
          "when": "A file that gives a texture's smaller mip levels names level 0, which is the texture itself (`body_mip0.png`), or a range that ends before it starts (`body_mip5-2.png`). A texture's name can also end in a `_mips_alpha` list that is empty or holds something other than a number from 0 to 255 (`body_mips_alpha255-300.png`), or in a list on a normal map, which cannot be faded (`body_nrm_mips_alpha255-0.png`)."
        },
        {
          "code": "texture_mip_overlap",
          "effect": "The texture is left out, as for `texture_too_small`.",
          "severity": "Error",
          "when": "Two files give the same mip level of one texture (`body_mip2.png` and `body_mip1-3.png` both give level 2)."
        },
        {
          "code": "texture_mip_level_missing",
          "effect": "The levels or values past the texture's smallest level are ignored, and the rest are used.",
          "severity": "Warning",
          "when": "A file gives mip levels past a texture's smallest one, which for a 256x256 texture is level 8 (`body_mip7-9.png` names a level 9 it does not have), or a `_mips_alpha` list holds more values than the texture has levels once compiled."
        },
        {
          "code": "portrait_header_rewritten",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "A `.dds` portrait's DX10 extension header was rewritten, its pixels unchanged, because a portrait with such a header crashed PES 2019."
        },
        {
          "code": "material_texture_unused",
          "effect": "The role is left out of the built material.",
          "severity": "Info",
          "when": "A material names a texture for a role that has no sampler in the version compiled for (`metalness` on PES 2015 to 2017, or a sampler of the source game's material table that the target does not carry)."
        },
        {
          "code": "bone_folded_for_version",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "A converted model uses a bone the target version's skeleton lacks, or one whose name means another bone there, so its weights were moved to the bone that does its work there."
        },
        {
          "code": "skeleton_retargeted",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "A converted model was moved to fit the skeleton of the version compiled for, where its bones, or the head it hangs on, stand elsewhere (by more than a small tolerance)."
        },
        {
          "code": "bone_matrix_unknown",
          "effect": "The model is built as it is. Check the player in the game.",
          "severity": "Warning",
          "when": "A converted model has a bone that neither PES 2021's skeletons nor a `.skl` beside the model holds, so the compiler cannot tell where it stands, and the mesh it moves may sit in the wrong place."
        },
        {
          "code": "bone_slot_dropped",
          "effect": "The vertex now skins differently. Check the player in the game.",
          "severity": "Warning",
          "when": "A converted mesh's vertex was weighted to a bone slot past the mesh's bone group, so the slot was zeroed and the vertex's weights renormalized."
        },
        {
          "code": "bone_folded_by_position",
          "effect": "Check the player in the game.",
          "severity": "Warning",
          "when": "A converted model uses a bone the target version lacks, with no fold-table entry, so it was folded onto the nearest target body bone by rest position, and that is a guess."
        },
        {
          "code": "material_family_approximated",
          "effect": "The material may render differently. Check the player in the game.",
          "severity": "Warning",
          "when": "No shader rule named a converted material's shader, so its family, and with it the target shader, is the closest fit."
        },
        {
          "code": "material_split_by_flags",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "Meshes of one material carried different flags, so it was split into two materials in the converted model."
        },
        {
          "code": "material_parameter_dropped",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "A parameter of the source game's material table that the target shader does not carry was dropped from a converted material."
        },
        {
          "code": "sampler_settings_defaulted",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "A `.mtl` sampler name with no stored settings was written with the default settings in the converted model."
        },
        {
          "code": "vertex_bitangents_dropped",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "A `.model` mesh's bitangents were dropped on conversion, because the `.fmdl` format has no place for them. The game derives them."
        },
        {
          "code": "dummy_texture_added",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "A shaded or metal material with no normal or specular map got the game's dummy texture for the sampler an `.fmdl` requires."
        },
        {
          "code": "native_field_dropped",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "A converted model had a value the target format has no place for. It holds nothing the game would show."
        },
        {
          "code": "mesh_flags_dropped",
          "effect": "Check the player in the game.",
          "severity": "Warning",
          "when": "An `.fmdl` mesh flag a `.mtl` cannot express (`no_shadow_cast`) was dropped on conversion to `.model`, so the mesh casts a shadow where the source did not. An `.fmdl` whose meshes are all hidden is left out with `model_hidden_dropped`."
        },
        {
          "code": "model_hidden_dropped",
          "effect": "The file is left out and nothing is built from it, but the folder's other models are still built.",
          "severity": "Info",
          "when": "Every mesh of an `.fmdl` read for PES 2015 to 2017 is hidden (`invisible`), so in PES 2018 to 2021 the game drew nothing of it (a blank head's `oral.fmdl`, a one-sided `Gloves/` folder's other side). A `.common` link naming it is reported the same way, unless it names a kit's set (`pants_kitN`) that also holds a visible model."
        },
        {
          "code": "static_bone_added",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "An unskinned mesh was weighted to the `static` bone an `.fmdl` needs."
        },
        {
          "code": "weight_clamped",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "A vertex weight above 1 was clamped to the `.fmdl` weight's maximum."
        },
        {
          "code": "empty_mesh_bone_group_dropped",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "A mesh with no vertices had its bone group written empty, because it skins nothing."
        },
        {
          "code": "model_gltf_unsupported",
          "effect": "The folder is left out, and a player folder linking it is left out with it (a `Collars/` or `Common/` file is left out alone), even with `pass_through` on. Convert the model to the game's own format; a `Collars/` glTF is reported even beside the converted model, so move the glTF out of `Collars/`.",
          "severity": "Error",
          "when": "A model is a `.glb` or `.gltf`, which the compiler does not read yet. `compile` reports one with no model of its name in the game's own format beside it, and ignores one with such a model beside it. glTF files in `Collars/` are reported even beside a model of their name, and they are the only ones `check` reports."
        },
        {
          "code": "model_conversion_failed",
          "effect": "In a player's folder, that part (face, boots or gloves) is left out, but the other parts still build. Shared folders are left out whole. In `Common/`, on PES 2015 to 2017, the other models and `.mtl` files of the same folder are left out with it. All this happens even with `pass_through` on. Collar files are left out alone, so the kits wear the game's own collar.",
          "severity": "Error",
          "when": "A model the compiler must convert cannot be converted or written, or its converted form triggers an Error in its format's checks."
        },
        {
          "code": "vertex_too_far_from_origin",
          "effect": "If the export's own file has it, the folder is left out (a `Common/` or `Collars/` file is left out alone). If a converted model has it, that part of a player's folder (face, boots or gloves) is left out, or the whole shared folder, or the collar file alone. All of this happens even with `pass_through` on.",
          "severity": "Error",
          "when": "A model has a vertex more than 5000 units from the origin, which lags the game for the whole matchday (an export's file is checked as it is, a converted one in its target form)."
        },
        {
          "code": "model_broken",
          "effect": "The folder is left out (a `Common/` or `Collars/` file is left out alone), even with `pass_through` on.",
          "severity": "Error",
          "when": "A model file (`.fmdl` or `.model`) cannot be read."
        },
        {
          "code": "mtl_broken",
          "effect": "The folder is left out (a `Common/` file is left out alone), even with `pass_through` on.",
          "severity": "Error",
          "when": "A `.mtl` does not parse."
        },
        {
          "code": "common_model_beaten_dropped",
          "effect": "The file is left out too, and the players linking it get `link_target_dropped`.",
          "severity": "Info",
          "when": "A `Common/` model was not used because one of its name in the game's own format is beside it, and that one was left out for a problem of its own."
        },
        {
          "code": "fmdl_texture_not_found",
          "effect": "The part is kept, with one line per missing texture: a mesh naming it shows without it.",
          "severity": "Warning",
          "when": "A mesh names a texture that is not in the folder, nor, for a path into the team's Common, in `Common/` or an earlier CPK. It may still be in an installed CPK that could not be checked."
        },
        {
          "code": "fmdl_texture_kit_path",
          "effect": "Kept with the path unchanged. Parts that should follow the kit use a `team_kit` or `kitN` texture instead.",
          "severity": "Warning",
          "when": "In PES 2018 to 2021, a texture path a mesh names points into the game's kit texture folder (`/Assets/pes16/model/character/uniform/texture/`), where the modded exe swaps those files per match, so the model would not show the kit it names."
        },
        {
          "code": "fmdl_common_path_invalid",
          "effect": "The model's folder is left out (a `Common/` or `Collars/` file is left out alone). Write the team's Common as `team_common_folder/`, or `team_folder` in the long form. `export-upgrader upgrade` respells an `.fmdl` that names an old folder, in an old export (a Midcup export, for a model on its own).",
          "severity": "Error",
          "when": "An `.fmdl` names a texture by a path into the common folder that starts with `common/` or `Common/`, has a folder after `common_folder/` (even `common_folder/team_folder/`), or has a folder other than `team_folder` (the team's Common) or `sourceimages` after `/Assets/pes16/model/character/common/` (`000`, a team ID, `XXX` or a team's name, for instance)."
        },
        {
          "code": "dummy_kit_name_old",
          "effect": "The folder is left out (a `Common/` or `Collars/` file is left out alone, but on PES 2018 to 2021 a `Common/` `.mtl` takes every folder that uses it instead). Name the texture `team_kit` in the model or `.mtl` (`team_gk_kit` for a keeper's); `export-upgrader upgrade` respells it in an old export (a Midcup export, for a model on its own).",
          "severity": "Error",
          "when": "A model or `.mtl` names the team's kit texture by its old name, `dummy_kit` or `dummy_gk_kit`."
        },
        {
          "code": "kit_token_old",
          "effect": "The folder is left out (in `Common/`, only that file or folder is, but on PES 2018 to 2021 an old token inside a `Common/` `.mtl` takes every folder that uses it instead). Spell the token `kit1` to `kit9`, `kitN` or `kitF` (`gk_kit` and the same ending for a keeper's); `export-upgrader upgrade` respells it in an old export (a Midcup export, for a model on its own).",
          "severity": "Error",
          "when": "The name of a file or folder, or a path that a model, a `.mtl` or a `face.xml` names, holds the old kit token: `u0`, three letters or digits, then `p` or `g` and a digit (`kit6_u0827p0.dds`)."
        },
        {
          "code": "folder_pack_failed",
          "effect": "What could not be packed is left out: a file, a folder, or one part of a player (face, boots or gloves). The line's `error` says why.",
          "severity": "Error",
          "when": "A folder's files, `Common/`'s, or a single file such as a portrait or the logo could not be packed for the output."
        },
        {
          "code": "dpfilelist_missing",
          "effect": "It is an Error when the run installs: the CPK is left in the output folder and the save is not touched. It is a Warning in `--mode test`, `--mode sideload` or with `--no-deploy`, which install nothing, so every bin is built on the bundled base.",
          "severity": "Error or Warning",
          "when": "The game's `download/` folder has no `DpFileList.bin`, so no installed CPK could be checked."
        },
        {
          "code": "installed_bin_unreadable",
          "effect": "The compile stops before any export is read, and the previous CPK is kept.",
          "severity": "Fatal",
          "when": "An installed `DpFileList.bin`, a CPK it lists, or a bin inside one cannot be read or parsed."
        },
        {
          "code": "bin_source",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "The line names which installed CPK supplied a file the compile builds on, or `bundled` for the compiler's own copy."
        },
        {
          "code": "template_override_unreadable",
          "effect": "The run stops before it reads or writes anything else, so the previous CPK is kept. Fix or remove what the line's `path` names.",
          "severity": "Fatal",
          "when": "The data folder's `templates/` or a file in it cannot be read, or a bin in it does not parse as its kind."
        },
        {
          "code": "template_override_active",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "A file of the data folder's `templates/` replaces the compiler's built-in file of its name for the run."
        },
        {
          "code": "bin_header_repaired",
          "effect": "The headers are rewritten and each entry's other bytes kept, so those teams' colors may be wrong until their exports are compiled again.",
          "severity": "Warning",
          "when": "A team color or kit color file the compile builds on held entries whose header was not their position's (a damaged installed bin, whatever wrote it)."
        },
        {
          "code": "duplicate_path",
          "effect": "The `overrides/` file wins and the built one is left out.",
          "severity": "Warning",
          "when": "A file built for the CPK lands at the path of a file of the data folder's `overrides/`."
        },
        {
          "code": "cpk_write_failed",
          "effect": "The compile stops. The partial file is discarded and the previous CPK stays as it was.",
          "severity": "Fatal",
          "when": "The CPK could not be written."
        },
        {
          "code": "output_commit_failed",
          "effect": "The compile stops. The previous CPKs stay as they were, but `livecpk` or `test_output` can be left with files missing. Close any program that uses the files there and compile again.",
          "severity": "Fatal",
          "when": "A finished CPK or output folder could not be moved into its final place."
        },
        {
          "code": "patch_written",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "The run wrote `aesthetics_patch.toml` to the output folder."
        },
        {
          "code": "patch_write_failed",
          "effect": "The compile stops. If the new CPKs were already installed in `download/`, the old ones are put back. New files already in the output folder or in `livecpk` stay there.",
          "severity": "Fatal",
          "when": "The `aesthetics_patch.toml` could not be written."
        },
        {
          "code": "savefile_autodetected",
          "effect": "Nothing to do. If the save you play with is another one, set `savefile_path` to it.",
          "severity": "Info",
          "when": "The `savefile_path` setting at `auto` found your save under `Documents\\KONAMI`. When it finds several, it takes the newest."
        },
        {
          "code": "savefile_missing",
          "effect": "The save step is skipped. To apply the patch to a save yourself, click Apply in Save editor at the end of the message in the window's log, or use `UTW save-editor apply-patch` from a terminal.",
          "severity": "Warning",
          "when": "The run's patch holds entries (players' looks, their boots and gloves IDs and, from an export marked `write_names`, their names and shirt names) and no savefile is configured or found. A configured path naming a folder is `savefile_invalid` instead."
        },
        {
          "code": "savefile_skipped_pes_running",
          "effect": "The save step is skipped, because the game can write its own copy over the save when you leave Edit mode. Leave the game's Edit mode, then compile again: in the window, click Update save when it asks, and from a terminal, add `--edit-mode-closed`.",
          "severity": "Warning",
          "when": "Savefile changes are pending, the savefile is the game's own save, and the PES version the run compiled for is running (another version running, or a savefile at any other path, does not count). In the window, the question about the save was not answered with Update save. From a terminal, `compile` was not given `--edit-mode-closed`."
        },
        {
          "code": "savefile_write_failed",
          "effect": "After a deployment this is Fatal: the old CPKs are put back in `download/`, and the new ones go to the output folder. In `--mode sideload` it is an Error, and the new `livecpk` files stay in place.",
          "severity": "Error or Fatal",
          "when": "The savefile could not be updated, because the patch could not be applied or the file could not be written back."
        },
        {
          "code": "savefile_invalid",
          "effect": "The save is not modified. This is Fatal, and it stops the compile before any export is read. If the save changed during the compile, the old CPKs are put back in `download/`, and the new ones go to the output folder. In `--mode sideload` it is an Error, and the new `livecpk` files stay in place.",
          "severity": "Error or Fatal",
          "when": "The configured or found savefile cannot be read, or it is for a PES version other than the one compiled for."
        },
        {
          "code": "savefile_written",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "The patch was applied to your save, which was replaced, with the previous file kept beside it as `.bak`."
        },
        {
          "code": "savefile_edits_overwritten",
          "effect": "The exports' values were written over the changes. The save as it was before this compile still has them, and is kept beside your save, with `.bak` added to its name, until the save is written again. So open the `.bak` in the Save editor first, to see what the changes were. To keep one, make it again in PES or in the Save editor. The Compiler's window then shows a notice about the changed player: click Show in it, and bring the change into the export before you compile again.",
          "severity": "Warning",
          "when": "The save held looks, names, boots or gloves that someone changed after an earlier compile, in PES's Edit mode for example, or another save was put in its place. The exports have other values for them."
        },
        {
          "code": "savefile_team_missing",
          "effect": "That team's entries are not applied, but the rest are. Saves holding none of the patch's players are not rewritten.",
          "severity": "Error",
          "when": "A team the patch covers is not in the save."
        },
        {
          "code": "savefile_player_missing",
          "effect": "His entries are not applied, but the rest are.",
          "severity": "Error",
          "when": "A player the patch covers is not in the save, though his team is (the save editor's `apply-patch` reports the same skip)."
        },
        {
          "code": "deploy_skipped_by_flag",
          "effect": "The save step is skipped.",
          "severity": "Info",
          "when": "`--no-deploy` was given, so the CPK was left in the output folder instead of being installed. Compiles that write several CPKs show one line for each."
        },
        {
          "code": "pes_folder_not_found",
          "effect": "Deployment is skipped, so the CPK is left in the output folder and the save is not touched. Set `PES folder` to the game's install folder.",
          "severity": "Error",
          "when": "The run installs, but `PES folder` does not point at an existing folder (no PES installed, or the setting is wrong)."
        },
        {
          "code": "pes_version_mismatch",
          "effect": "The CPK is still installed. Check the two settings.",
          "severity": "Warning",
          "when": "The `PES folder` holds no exe of the version compiled for (`PES2021.exe` for PES 2021), which suggests a wrong `PES version` or `PES folder` setting."
        },
        {
          "code": "dpfilelist_not_official",
          "effect": "A compile goes ahead anyway. Click `Upgrade DpFileList`, in the Compiler's toolbar, to see what the official list would change and install it. In a terminal, `UTW compiler upgrade-dpfl` shows it, and the same with `--yes` installs it.",
          "severity": "Warning",
          "when": "The game's `DpFileList.bin` differs from the cup's official list (it is missing entries, it has entries the official list does not, or the order is different), while every CPK of this compile is listed."
        },
        {
          "code": "dpfilelist_cpk_missing",
          "effect": "A compile goes ahead anyway, but the save step is skipped. Click `Upgrade DpFileList`, in the Compiler's toolbar, to see what it would change and write a placeholder for each official entry missing its file. In a terminal, `UTW compiler upgrade-dpfl` shows it, and the same with `--yes` writes them.",
          "severity": "Warning",
          "when": "The game's `DpFileList.bin` names CPKs, other than this compile's own, with no file in `download/`, so the game rejects the whole `download/` folder and loads none of its CPKs."
        },
        {
          "code": "dpfilelist_outdated",
          "effect": "A compile stops before compiling anything: nothing is installed or written, and the save is not touched. Click `Upgrade DpFileList`, in the Compiler's toolbar, to see what the official list would change and install it, then compile again. In a terminal, `UTW compiler upgrade-dpfl` shows it, and the same with `--yes` installs it.",
          "severity": "Fatal",
          "when": "The cup's official list names one or more CPKs of this compile that the game's older `DpFileList.bin` lacks."
        },
        {
          "code": "dpfilelist_cpk_renamed",
          "effect": "The game still loads it under the official list.",
          "severity": "Info",
          "when": "The DpFileList upgrade renamed a CPK of an older DLC to the official name of its kind."
        },
        {
          "code": "dpfilelist_placeholder_written",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "The DpFileList upgrade wrote the empty placeholder CPK for an official entry with no file in `download/`."
        },
        {
          "code": "dpfilelist_replaced",
          "effect": "The old list, when there was one, is kept beside it as `DpFileList.bin.bak`, replacing an older backup.",
          "severity": "Info",
          "when": "The DpFileList upgrade replaced the game's `DpFileList.bin` with the official one."
        },
        {
          "code": "dpfilelist_cpk_dropped",
          "effect": "The game no longer loads it. If its file is still in `download/`, you can delete it.",
          "severity": "Warning",
          "when": "The DpFileList upgrade found no free official name for a CPK of the old list that the official one does not have."
        },
        {
          "code": "dpfilelist_cpk_deleted",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "Upgrade DpFileList deleted a CPK the official list does not name, because you ticked its box in the dialog."
        },
        {
          "code": "dpfilelist_up_to_date",
          "effect": "Nothing is written.",
          "severity": "Info",
          "when": "The DpFileList upgrade found that the game's `DpFileList.bin` already is the official one, and every CPK it names is in `download/`."
        },
        {
          "code": "dpfilelist_upgrade_planned",
          "effect": "Nothing is written. Run it again with `--yes` to do them.",
          "severity": "Info",
          "when": "`upgrade-dpfl` ran without `--yes`, so the lines before this one are what `--yes` would do."
        },
        {
          "code": "cpk_name_unlisted",
          "effect": "A compile stops before building anything. Change each of those names to one the list has, in the setting that holds it (`cpk_name`, `bins_cpk_name` or `refs_cpk_name`), then compile again.",
          "severity": "Fatal",
          "when": "One or more of this compile's CPK names are in neither the game's `DpFileList.bin` nor the cup's official list."
        },
        {
          "code": "cpk_slots_exhausted",
          "effect": "The compile stops and no CPK is written. Raise `cpk_part_max_size`, or ask for a list with more slots.",
          "severity": "Fatal",
          "when": "With `multicpk_mode` on, the teams do not fit the numbered CPK slots the official list has, at `cpk_part_max_size` each."
        },
        {
          "code": "cpk_team_exceeds_cap",
          "effect": "The compile stops and no CPK is written. Raise `cpk_part_max_size`.",
          "severity": "Fatal",
          "when": "With `multicpk_mode` on, one team's content alone is larger than `cpk_part_max_size`, and a team is never split."
        },
        {
          "code": "cpk_size_over_limit",
          "effect": "It is written whole and the game loads it, but the cup DLC's repository cannot hold a file that large.",
          "severity": "Warning",
          "when": "The single output CPK is larger than `cpk_part_max_size`."
        },
        {
          "code": "old_cpk_locked",
          "effect": "Deployment is skipped, so the CPK is left in the output folder and the save is not touched. Close PES and compile again.",
          "severity": "Error",
          "when": "The old CPK in `download/` could not be replaced, most likely because PES is running."
        },
        {
          "code": "deploy_target_unwritable",
          "effect": "Deployment is skipped, so the CPK is left in the output folder and the save is not touched. The line's `error` says why: free some space on the drive, or run Unlimited Tool Works as administrator, then compile again.",
          "severity": "Error",
          "when": "The `download/` folder, or the old CPK in it, cannot be written, usually because the game is under `Program Files`, which needs administrator rights, or because its drive is full."
        },
        {
          "code": "overrides_active",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "The data folder's `overrides/` holds files, and each goes into the CPK at its path under the folder (into `livecpk/` in `--mode sideload`)."
        },
        {
          "code": "teamnotes_write_failed",
          "effect": "The run's CPK stays in place, and the notes file is left as it was.",
          "severity": "Error",
          "when": "`teamnotes.txt` could not be written, or a previous one could not be removed, in the output folder."
        },
        {
          "code": "source_changed_during_run",
          "effect": "The compile stops, so the output it was building is discarded and nothing is installed. Run it again.",
          "severity": "Fatal",
          "when": "A file the run read is gone, or its size or modified time changed since the export was listed (for an archive, the archive file's)."
        },
        {
          "code": "fmdl_mesh_over_bone_limit",
          "effect": "The folder is left out (a `Common/` or `Collars/` file is left out alone), but `pass_through` packs it as it is.",
          "severity": "Error",
          "when": "In PES 2018 to 2021, a mesh of an `.fmdl` is over a hard bone limit of the format, so the game cannot load it."
        },
        {
          "code": "fmdl_mesh_over_vertex_limit",
          "effect": "The folder is left out (a `Common/` or `Collars/` file is left out alone), but `pass_through` packs it as it is.",
          "severity": "Error",
          "when": "In PES 2018 to 2021, a mesh of an `.fmdl` is over a hard vertex limit of the format, so the game cannot load it."
        },
        {
          "code": "fmdl_mesh_over_face_limit",
          "effect": "The folder is left out (a `Common/` or `Collars/` file is left out alone), but `pass_through` packs it as it is.",
          "severity": "Error",
          "when": "In PES 2018 to 2021, a mesh of an `.fmdl` is over a hard face limit of the format, so the game cannot load it."
        },
        {
          "code": "fmdl_face_index_out_of_range",
          "effect": "The folder is left out (a `Common/` or `Collars/` file is left out alone), but `pass_through` packs it as it is.",
          "severity": "Error",
          "when": "A face of an `.fmdl` names a vertex that does not exist."
        },
        {
          "code": "fmdl_mesh_unassigned",
          "effect": "The folder is left out (a `Common/` or `Collars/` file is left out alone), but `pass_through` packs it as it is.",
          "severity": "Error",
          "when": "No mesh group of an `.fmdl` lists one of its meshes, so the file would not contain it."
        },
        {
          "code": "fmdl_bone_slot_out_of_range",
          "effect": "Nothing to do.",
          "severity": "Warning",
          "when": "A vertex of an `.fmdl` is weighted to a bone slot past the mesh's bone group, so the game ignores that weight (the game's own models do this)."
        },
        {
          "code": "fmdl_mesh_empty",
          "effect": "Nothing to do.",
          "severity": "Warning",
          "when": "A mesh of an `.fmdl` has no faces."
        },
        {
          "code": "fmdl_duplicate_bone_name",
          "effect": "Nothing to do.",
          "severity": "Warning",
          "when": "An `.fmdl` has two bones of one name, which makes merges and `.skl` matching ambiguous."
        },
        {
          "code": "fmdl_weights_not_normalized",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "The weights of an `.fmdl` vertex sum to neither 255 nor 0."
        },
        {
          "code": "fmdl_material_unused",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "An `.fmdl` has a material that no mesh uses."
        },
        {
          "code": "model_mesh_over_bone_limit",
          "effect": "The folder is left out (a `Common/` or `Collars/` file is left out alone), but `pass_through` packs it as it is.",
          "severity": "Error",
          "when": "In PES 2015 to 2017, a mesh of a `.model` is over a hard bone limit of the format, so the game cannot load it."
        },
        {
          "code": "model_mesh_over_vertex_limit",
          "effect": "The folder is left out (a `Common/` or `Collars/` file is left out alone), but `pass_through` packs it as it is.",
          "severity": "Error",
          "when": "In PES 2015 to 2017, a mesh of a `.model` is over a hard vertex limit of the format, so the game cannot load it."
        },
        {
          "code": "model_mesh_over_face_limit",
          "effect": "The folder is left out (a `Common/` or `Collars/` file is left out alone), but `pass_through` packs it as it is.",
          "severity": "Error",
          "when": "In PES 2015 to 2017, a mesh of a `.model` has more than 21,845 faces, the most that the Compiler accepts."
        },
        {
          "code": "model_face_index_out_of_range",
          "effect": "The folder is left out (a `Common/` or `Collars/` file is left out alone), but `pass_through` packs it as it is.",
          "severity": "Error",
          "when": "A face of a `.model`, at any detail level, names a vertex that does not exist."
        },
        {
          "code": "model_bone_slot_out_of_range",
          "effect": "Nothing to do.",
          "severity": "Warning",
          "when": "A vertex of a `.model` is weighted to a bone slot past the mesh's bone group."
        },
        {
          "code": "model_mesh_empty",
          "effect": "Nothing to do.",
          "severity": "Warning",
          "when": "A mesh of a `.model` has no faces."
        },
        {
          "code": "model_duplicate_bone_name",
          "effect": "Nothing to do.",
          "severity": "Warning",
          "when": "A `.model` has two bones of one name."
        },
        {
          "code": "model_lod_record_mismatch",
          "effect": "Nothing to do.",
          "severity": "Warning",
          "when": "A `.model`'s level-of-detail record disagrees with its meshes' levels."
        },
        {
          "code": "model_weights_not_normalized",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "The weights of a `.model` vertex do not sum to 1."
        },
        {
          "code": "model_degenerate_face",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "A face of a `.model` uses one vertex twice."
        },
        {
          "code": "model_material_unused",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "A `.model` has a material name that no mesh uses."
        },
        {
          "code": "mtl_material_duplicate",
          "effect": "The folder is left out (a `Common/` file is left out alone), but `pass_through` packs it as it is.",
          "severity": "Error",
          "when": "A `.mtl` lists one material twice."
        },
        {
          "code": "mtl_state_invalid",
          "effect": "The folder is left out (a `Common/` file is left out alone), but `pass_through` packs it as it is.",
          "severity": "Error",
          "when": "A `.mtl` state value is out of range (a `ztest` other than 1, or a `blendmode` or `alphablend` other than 0 or 1)."
        },
        {
          "code": "mtl_blendmode_nonzero",
          "effect": "Nothing to do.",
          "severity": "Warning",
          "when": "A `.mtl` sets `blendmode` to 1 (it works, but is not recommended)."
        },
        {
          "code": "mtl_state_missing",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "A `.mtl` has no state names, so the defaults are used."
        },
        {
          "code": "mtl_state_nonrecommended",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "A `.mtl`'s `alphablend` and `zwrite` combination is not recommended."
        },
        {
          "code": "mtl_state_unknown",
          "effect": "Kept as written.",
          "severity": "Info",
          "when": "A `.mtl` has a state name that is not one of the seven the compiler knows (`shadowcaster`, which some of the game's own files carry)."
        },
        {
          "code": "model_material_undefined",
          "effect": "The model is compiled. The game shows that material as the player's kit when the model's type is `shirt`, `collar`, `uniform` or `uniform_sub`, and usually as plain white otherwise. The type is the one that `face.xml` gives the model. Without a `face.xml`, the end of the name gives it: `_shirt` or `_uniform`, or `_model_type_` and any type, as in `cape_model_type_collar.model`. For another look, define the material in the `.mtl`.",
          "severity": "Warning",
          "when": "The `.mtl` of a `.model` does not define a material that the model uses. Materials used only by meshes with no face, or too small to see (under a millimetre), are not reported."
        },
        {
          "code": "nested_folders_fixed",
          "effect": "The export is read as if the extra level were not there. Repack the export without it.",
          "severity": "Warning",
          "when": "The export's content sits one level too deep, inside a single folder."
        },
        {
          "code": "nested_root_ambiguous",
          "effect": "The export is not compiled. Keep one root.",
          "severity": "Error",
          "when": "Several folders inside the export each look like its root."
        },
        {
          "code": "nested_root_conflict",
          "effect": "The export is not compiled.",
          "severity": "Error",
          "when": "A file at the export's root and one inside the nested folder resolve to the same place."
        },
        {
          "code": "players_txt_invalid",
          "effect": "The export is not compiled. Empty team rosters stay valid for kit-only exports.",
          "severity": "Error",
          "when": "`players.txt` is not valid UTF-8, or it has no valid line in a referee export."
        },
        {
          "code": "refs_txt_ignored",
          "effect": "`players.txt` is used and `refs.txt` is ignored.",
          "severity": "Warning",
          "when": "A referee export holds both `players.txt` and the old `refs.txt` name."
        },
        {
          "code": "source_read_failed",
          "effect": "An optional root file that cannot be read is left out. Portraits, logos, collars and referee markers that cannot be read are left out alone, while files that their folder cannot do without take the folder with them. If a player's model passes the check and cannot be read by the compile, only its part (face, boots or gloves) is left out. When required metadata cannot be read or the source is unusable, the export is left out.",
          "severity": "Error",
          "when": "A file of the export could not be read when it was needed."
        },
        {
          "code": "export_empty",
          "effect": "The export is not compiled.",
          "severity": "Error",
          "when": "No usable content was found at the export's root."
        },
        {
          "code": "team_name_unknown",
          "effect": "The export is not compiled. Check the name against the teams list, or add the team to it.",
          "severity": "Error",
          "when": "The export's first word names no team in the teams list (the `teams_list_path` file)."
        },
        {
          "code": "teams_list_read_only",
          "effect": "The teams list is not changed. Make that folder writable or fix the file, then type the ID again.",
          "severity": "Warning",
          "when": "An ID typed into an export's ID cell in the grid could not be added to the teams list (the `teams_list_path` file): the folder that holds the file is missing or cannot be written to, or the file cannot be read as a teams list."
        },
        {
          "code": "export_tag_missing",
          "effect": "The export is not compiled. Rename it `<team> Full ...` or `<team> Midcup ...`.",
          "severity": "Error",
          "when": "A team export's name has neither `Full` nor `Midcup` as its second word."
        },
        {
          "code": "export_layout_old",
          "effect": "The export is not compiled, and nothing else is reported about it. Run it through the Export upgrader once.",
          "severity": "Error",
          "when": "The export is in the old layout, which the compiler does not read: it has a root folder named `Kit Configs`, `Kit Textures` or `Other` (kits live in `Kits/`), or it is a referee export with a `Refs list.txt` and no folder in `Players/`."
        },
        {
          "code": "players_txt_missing",
          "effect": "The export is not compiled.",
          "severity": "Error",
          "when": "A referee export has no `players.txt` (nor the old `refs.txt` name)."
        },
        {
          "code": "players_txt_line_invalid",
          "effect": "That line of `players.txt` is ignored.",
          "severity": "Error",
          "when": "A nonblank line of `players.txt` does not give a slot number and a folder name."
        },
        {
          "code": "players_txt_slot_invalid",
          "effect": "That line of `players.txt` is ignored.",
          "severity": "Error",
          "when": "A `players.txt` line's slot is outside 01-23 (teams) or 01-35 (refs)."
        },
        {
          "code": "players_txt_slot_duplicate",
          "effect": "The export is not compiled.",
          "severity": "Error",
          "when": "`players.txt` assigns the same slot more than once, so the roster is ambiguous."
        },
        {
          "code": "players_txt_target_missing",
          "effect": "That line of `players.txt` is ignored.",
          "severity": "Error",
          "when": "A `players.txt` line names a folder that does not exist. `closest`, if given, is probably the name meant."
        },
        {
          "code": "player_unlisted",
          "effect": "The folder is ignored.",
          "severity": "Warning",
          "when": "`players.txt` is present but does not list this player folder, whatever number its name carries."
        },
        {
          "code": "player_folder_number_invalid",
          "effect": "The folder is left out.",
          "severity": "Error",
          "when": "Without `players.txt`, a player folder's name is not a number from 1 to 23, alone or followed by a space or a `-` and the player's name (`05`, `05 Bob`, `05 - Bob`)."
        },
        {
          "code": "player_number_duplicate",
          "effect": "All of those folders are left out.",
          "severity": "Error",
          "when": "Without `players.txt`, two or more player folder names claim the same slot."
        },
        {
          "code": "file_type_disallowed",
          "effect": "With `strict_file_type_check` on, this is an Error and the folder is left out (in `Collars/`, only the file is left out). With it off, it is an Info and nothing is left out.",
          "severity": "Error or Info",
          "when": "A file sits where its kind is not allowed, anywhere in a player or shared folder, in a kit folder, or in `Collars/`: its extension is disallowed, it is a `.copy` link in a referee export, or, below a subfolder, it is a marker, a `settings.toml`, an `ingame_face.toml`, a `.copy` link or a per-player file."
        },
        {
          "code": "common_file_disallowed",
          "effect": "With `strict_file_type_check` on, this is an Error and the file is left out. With it off, it is an Info and nothing is left out.",
          "severity": "Error or Info",
          "when": "A file sits in `Common/` that is not model content (a model, `.mtl`, `materials.toml`, `.skl`, `.fclo`, `.xml`, `.bin`, texture or `.txt` note would be)."
        },
        {
          "code": "player_layout_proto",
          "effect": "The folder is left out, and nothing else is reported about it. Run the export through the Export upgrader once.",
          "severity": "Error",
          "when": "A referee export's player folder has a `face/`, `boots/`, `gloves/` or `common/` subfolder directly inside, the layout of older referee exports (in a team export those are ordinary subfolders)."
        },
        {
          "code": "shared_link_duplicate",
          "effect": "The folder is left out.",
          "severity": "Error",
          "when": "A player folder has more than one shared link for a part (face, boots or gloves), counted over the whole folder, subfolders included. Two links naming one folder count once."
        },
        {
          "code": "copy_link_duplicate",
          "effect": "The folder is left out. Keep one link.",
          "severity": "Error",
          "when": "A player folder has `.copy` links to more than one player. Two spellings of one ID count once."
        },
        {
          "code": "copy_link_with_face",
          "effect": "The folder is left out. Keep the link or the face, not both.",
          "severity": "Error",
          "when": "A player folder has a `.copy` link beside a face of the player's own, which the game would not show: an explicit face model (`face_high`, `hair_high` or `oral`, in any format), a `.common` link to one, a `Faces/` link or an `ingame_face.toml`."
        },
        {
          "code": "copy_link_id_invalid",
          "effect": "The folder is left out. Name the link after the player whose face to copy (`7511.copy`).",
          "severity": "Error",
          "when": "A `.copy` link's name is not a player's ID (a number other than 0), or is the ID of the player whose folder it is in."
        },
        {
          "code": "link_target_missing",
          "effect": "The folder is left out.",
          "severity": "Error",
          "when": "A link file names a shared folder that does not exist. `closest`, if given, is probably the name meant."
        },
        {
          "code": "common_link_missing",
          "effect": "The folder is left out.",
          "severity": "Error",
          "when": "A `.common` link names a file missing from `Common/` (a `kitN` name stands for its set, and so does a `kitN` folder of textures). In PES 2018 to 2021, a texture link is satisfied when a CPK listed before this compile's own holds it at the team's Common path. `closest`, if given, is probably the name meant."
        },
        {
          "code": "link_target_dropped",
          "effect": "The folder is left out, and `pass_through` does not apply (it is not reported when the setting keeps the target).",
          "severity": "Error",
          "when": "A shared-folder or `.common` link names a target that was left out for its own finding."
        },
        {
          "code": "shared_folder_orphaned",
          "effect": "The folder is ignored.",
          "severity": "Warning",
          "when": "A shared `Faces/`, `Boots/` or `Gloves/` folder is linked by no player."
        },
        {
          "code": "fpc_conflict",
          "effect": "The folder is left out. Keep one marker.",
          "severity": "Error",
          "when": "A player folder holds both `fpc_on` and `fpc_off`."
        },
        {
          "code": "ingame_face_marker_renamed",
          "effect": "The file is ignored, and the folder compiles as if the file were not there (a blank face package unless the folder gives a face or has a `.copy` link). Rename it `ingame_face.toml`: an empty one gives the game's default face.",
          "severity": "Error",
          "when": "A player folder holds `ingame_face` or `ingame_face.txt`, the in-game face marker's old name. The marker is now `ingame_face.toml`, which also holds the in-game face's keys."
        },
        {
          "code": "ingame_face_explicit_face_model",
          "effect": "The player folder is left out.",
          "severity": "Error",
          "when": "A player folder holds `ingame_face.toml` beside an explicit face model (`face_high`, `hair_high` or `oral`, in any format), a `.common` link to one, or a `Faces/` link, and any of them needs the face folder the marker suppresses."
        },
        {
          "code": "texture_stem_conflict",
          "effect": "The folder is left out (the model folder or the kit, or `all/` itself, so no kit inherits from it). In `Portraits/` and `Common/` only those files are left out.",
          "severity": "Error",
          "when": "Two or more images in one folder share a name, whatever their extensions (`hair.dds` beside `hair.png`, beside the link `hair.png.common`, or beside `hair_mips_alpha255-0.png`, which is `hair` too), or two or more in `Portraits/` share a number."
        },
        {
          "code": "fmdl_name_invalid",
          "effect": "The folder is left out. Rename the model, and any `.common` link to it, to end with `boots` in `Boots/`, or with `glove_l`, `glove_r`, `handL` or `handR` in `Gloves/` (`new_boots.fmdl`).",
          "severity": "Error",
          "when": "In PES 2018 to 2021, a model anywhere in a shared `Boots/` or `Gloves/` folder, or one a `.common` link there stands for, has a name that does not end with that kind of part."
        },
        {
          "code": "model_name_invalid",
          "effect": "The folder is left out. Rename the model to end with `boots` in `Boots/`, or with `glove_l`, `glove_r`, `handL` or `handR` in `Gloves/` (`new_boots.model`).",
          "severity": "Error",
          "when": "In PES 2015 to 2017, a model anywhere in a shared `Boots/` or `Gloves/` folder has a name that does not end with that kind of part."
        },
        {
          "code": "edithair_unsupported",
          "effect": "The folder is left out.",
          "severity": "Error",
          "when": "In PES 2015 to 2017, a `face_edithair.xml` or `hair.xml` sits anywhere in a player or shared folder."
        },
        {
          "code": "kits_folder_missing",
          "effect": "Placeholder kits replace the team's in the game. Add the kits, or write `Midcup` for `Full` in the export's name to keep the ones in the game.",
          "severity": "Warning",
          "when": "A team's `Full` export has no kits."
        },
        {
          "code": "kit_folder_invalid",
          "effect": "The kit is left out.",
          "severity": "Error",
          "when": "A `Kits/` subfolder's name is not a slot (`p1`-`p9`, `g1` or `all`), alone or followed by a space or a `-` and a label (`p1`, `p1 Lakers`, `p1 - Lakers`). `closest`, if given, is probably the name meant."
        },
        {
          "code": "kit_slot_duplicate",
          "effect": "All of those kits are left out; none is picked.",
          "severity": "Error",
          "when": "Two or more `Kits/` subfolders resolve to the same slot (`p1/` and `p1 - Lakers/`)."
        },
        {
          "code": "kit_texture_name_invalid",
          "effect": "The file is left out.",
          "severity": "Error",
          "when": "A kit texture's name does not carry the `kit` prefix (`kit.dds`, `kit_mask.dds`)."
        },
        {
          "code": "kit_layout_conflict",
          "effect": "The kit is left out. Keep one marker.",
          "severity": "Error",
          "when": "A kit folder holds both `pre-fox` and `fox` markers."
        },
        {
          "code": "kit_icon_invalid",
          "effect": "The default icon (3) is used.",
          "severity": "Warning",
          "when": "A kit's `icon_<N>` marker is numbered above 23, or the kit holds two or more (each is reported)."
        },
        {
          "code": "kit_all_file_ignored",
          "effect": "The file is ignored.",
          "severity": "Warning",
          "when": "`Kits/all/` holds something other than kit textures (`config.toml`, `colors.txt`, an `icon_<N>` marker, anything else)."
        },
        {
          "code": "kit_all_unused",
          "effect": "Nothing to do.",
          "severity": "Warning",
          "when": "`Kits/all/` is present, but there is no kit folder to inherit from it."
        },
        {
          "code": "kit_textures_inherited",
          "effect": "The textures are inherited from `all/`.",
          "severity": "Info",
          "when": "A kit lacks texture names that `Kits/all/` provides."
        },
        {
          "code": "portrait_name_invalid",
          "effect": "The file is left out.",
          "severity": "Error",
          "when": "A `Portraits/` file is not a texture named by a number from 1 to 23, alone or followed by a space or a `-` and any text (`05.dds`, `05 Bob.png`, `05 - Bob.png`)."
        },
        {
          "code": "portrait_missing",
          "effect": "The player is compiled without a portrait. Add a `portrait` image to his folder, or one named by his number (`05`) to `Portraits/`.",
          "severity": "Warning",
          "when": "In PES 2017 to 2021, a player in a team export has no portrait in his folder or in `Portraits/`; in a `Midcup` export, the CPKs installed before the one being compiled hold no portrait for him either."
        },
        {
          "code": "logo_missing",
          "effect": "The export is compiled without a logo. Add one at its root, or rename the export `<team> Midcup ...` if it only adds to what is installed.",
          "severity": "Error",
          "when": "A `Full` team export has no logo: no file at its root whose name starts with `logo`."
        },
        {
          "code": "logo_file_invalid",
          "effect": "No logo is built for the team: the `logo*` and `logo_small*` files are left out together, because the game needs all three logo sizes.",
          "severity": "Error",
          "when": "A root `logo*` file has an unknown tag in its name, is in a format the compiler does not read, or does not decode."
        },
        {
          "code": "logo_role_duplicate",
          "effect": "No logo is built for the team.",
          "severity": "Error",
          "when": "Two or more files claim the same logo role (several `logo*`, or several `logo_small*`)."
        },
        {
          "code": "logo_small_without_main",
          "effect": "No logo is built, because the small image is not a source for the large sizes.",
          "severity": "Error",
          "when": "A `logo_small*` image is present with no main `logo*`."
        },
        {
          "code": "root_file_unexpected",
          "effect": "The file or folder is ignored.",
          "severity": "Warning",
          "when": "An unknown file or folder sits at the export's root (a stale `wrapper/` beside a usable root included), or a file sits directly inside `Players/`, `Kits/`, `Faces/`, `Boots/` or `Gloves/`, all of which hold only folders."
        },
        {
          "code": "notes_found",
          "effect": "`compile` gathers it into `teamnotes.txt` in the output folder.",
          "severity": "Info",
          "when": "The export's root holds a non-empty `notes.txt`."
        },
        {
          "code": "notes_encoding_invalid",
          "effect": "The note is left out; the export otherwise compiles.",
          "severity": "Error",
          "when": "The root `notes.txt` is not valid UTF-8."
        }
      ],
      "title": "The Compiler",
      "topics": [
        {
          "body": "An export is a folder, a `.zip` or a `.7z` that holds one team's models, kits and images:\n\n```text\nco Full Spring 2026/\n    Players/05 - Bob/        a folder per player: his models, textures and settings\n    Faces/  Boots/  Gloves/  models several players wear\n    Common/                  models and textures any player can use\n    Kits/p1/                 a folder per kit: p1 to p9, and g1 for the goalkeeper\n    Portraits/05.png\n    Collars/collar_12.fmdl\n    logo.png\n    colors.txt               the team's colors\n    notes.txt                a note for whoever compiles the cup\n```\n\nThe window checks the exports by itself, and again a moment after anything in the exports folder\nchanges. To add an export, drop it on the Compiler's window, which copies it into that folder.\n\n**The export's name**\n\nThe first word is the team (`co` for /co/) and the second says what the export covers:\n\n- `Full` is everything the team has for the cup. It replaces the team's kits: one the\n  export does not hold is no longer offered in the game.\n- `Midcup` adds to what is installed. Its kit folders can leave out `config.toml`, the `kit`\n  texture or `colors.txt`, and the kits then keep the installed one.\n\nExports whose name has neither are not compiled. Their row in the window then has a button for\neach, which renames the export.\n\nReferee exports have `refs` as the first word of their name and need no second one.\n\n**Names inside the export**\n\nSome wrong names have a button that corrects them: a file with an extra `.txt`, which Windows may\nhide (`settings.toml.txt`, `players.txt.txt`), a portrait named `player_05.dds` and a player folder\nnamed `15_Snuffy`. Click the cell or the team's name that shows the problem, then **Rename** under the\nproblem's text. Exports in a `.zip` or `.7z` have no such button.\n\n**Players**\n\nThe names of player folders start with the player's number, from 1 to 23 (`05`, `05 Bob` or `05 - Bob`). A\n`players.txt` beside `Players` can give the numbers instead, one line per player: `05 Bob` gives\nnumber 5 to the folder `Bob`. It must then list every folder, and can list one folder under\nseveral numbers.\n\nThe names of the models say which part of the player they are:\n\n- boots: `boots`, or a name ending in `_boots` (`kit_boots.fmdl`);\n- gloves: `glove_l`, `glove_r`, `handL` or `handR`, or a name ending in `_` and one of them;\n- the face: any other name, or the boots when the folder holds an `ingame_face.toml` or a `.copy`\n  link.\n\nOn PES 2018 to 2021 several models for one part are merged into one, so the bones they have in common\nmust be the same in all of them. So must materials of the same name in `.fmdl` files. In `.model` files\nthose can differ, because the Compiler renames them.\n\nPlayer folders can sort their files into subfolders of any name. `settings.toml`,\n`ingame_face.toml`, `fpc_on`, `fpc_off`, `face.xml`, `face_diff.bin`, `face_diff.xml`,\n`fcl_hair_sim.fclo`, a `.copy` link and the `portrait` image are the exception: they go directly in\nthe player's folder.\n\n**Players with no face model**\n\nUnless they have another player's face (below), they show no head in the game, because their body model is\nexpected to bring one. For the head the game builds itself, add an `ingame_face.toml` to the player's folder.\nIt sets his face, hair and iris, and an empty one gives the game's default face.\n\n**Players with another player's face**\n\nAdd an empty file named after the other player's ID plus `.copy`: with `7511.copy` in his folder, he\nhas the face and hair of player 7511. Teammates' IDs are the team's ID followed by their two-digit\nnumber. The game shows that face in place of his own, so his folder cannot also have a `face_high`,\n`hair_high` or `oral` model, a `.face` link or an `ingame_face.toml`.\n\n**Models several players wear**\n\nPut the model in a folder of its own under `Faces`, `Boots` or `Gloves`, then add an empty file with\nthat folder's name to each player who wears it: `Crocs.boots` stands for `Boots/Crocs`,\n`Longhair.face` for `Faces/Longhair`, and `Keeper.gloves` for `Gloves/Keeper`. Players can link one\nfolder of each kind, and wear it together with any models of their own for that part.\n\nEach team has room for 17 shared `Boots` folders and 17 shared `Gloves` folders. Those that a single\nplayer links do not count.\n\n**The `Common` folder**\n\nTo give a player a file of `Common`, add an empty file named after it plus `.common`, at the same\nplace in his folder: `hair.dds.common` stands for `Common/hair.dds`, and `face/torso.fmdl.common`\nfor `Common/face/torso.fmdl`. The game then loads one copy of the texture for the whole team.\n\nModels and `.mtl` files can also name a texture there by its path, starting with `team_common_folder/`.\nThe game's own common textures start with `common_folder/`.\n\n**Textures**\n\nAny of `.dds`, `.ftex`, `.png`, `.jpg`, `.bmp`, `.webp`, `.tga`, `.tif` and `.jxl` works, on every PES\nversion. The sizes the game can load are:\n\n- PES 2015 to 2017: width and height a multiple of 4. The kits' main texture needs powers of two (512,\n  1024, 2048), up to 2048.\n- PES 2018 to 2021: width or height a power of two.\n- Portraits: width and height a power of two.\n\nNormal maps saved as an uncompressed `.dds` or `.ftex` need a name ending in `_nrm`\n(`skin_nrm.dds`), because the game only reads compressed ones.\n\n**Mip levels of your own**\n\nThe farther the camera is from a texture, the smaller the copy of it the game draws, called a mip level: level 0 is the texture\nitself, level 1 half its size, level 2 a quarter, and so on. The Compiler makes these levels from the texture, unless it is a\n`.dds` or `.ftex` that carries its own. You can give your own in two ways, to make a part fade or change with the distance.\nBoth work for the textures of your models, in a player's folder, a shared one or `Common`, and not for kits or portraits.\n\n- Name an image after the texture plus `_mip2` to give level 2 (`body_mip2.png`, beside `body.png`). `_mip2-4` gives levels 2 to\n  4, and `_mip3+` level 3 and every smaller one. The image can be any size: it is resized to each level. Every level no image\n  gives is then made from the texture, even when the `.dds` or `.ftex` carried its own.\n- `_mips_alpha` and a list of values at the end of the texture's own name fade its levels one by one, 255 keeping a level as it is\n  and 0 making it invisible: `body_mips_alpha255-255-127-0.png` keeps levels 0 and 1, makes level 2 half as opaque and every\n  smaller level invisible, since the last value goes on for the levels after it. Levels given by a `_mip` image are used as drawn,\n  not faded, and the image's name leaves out `_mips_alpha` and the list: `body_mip1.png` beside `body_mips_alpha255-255-127-0.png`. Models\n  still name the texture `body`. `.dds` and `.ftex` files that carry smaller levels have their own faded, and those that carry none get\n  them made if the list has two values or more. Normal maps cannot be faded this way.\n\n**Textures that change with the kit**\n\nModels that name the texture `team_kit` show the kit being worn (`team_gk_kit` for a\ngoalkeeper's).\n\nFor a texture of your own per kit, name the files `pants_kit1.dds`, `pants_kit2.dds` and so on, and\nhave the model name `pants_kitN`. Kits with no file of their own get `pants_kitF.dds`. On PES 2015 to\n2017 the models of a player's face can change with the kit in the same way (`pants_kit1.model`).\n\n**Materials (`.mtl`)**\n\n`.model` files use the `.mtl` whose name is the start or the end of their own (`body.mtl` for\n`body_high.model`), else `materials.mtl`, else any other. One in the model's own subfolder comes\nbefore one in the player's folder. Materials of the model that the `.mtl` does not define give a\nwarning, and show as plain white or as the player's kit.\n\n**Models made for the other games**\n\nPES 2015 to 2017 load `.model` files and PES 2018 to 2021 load `.fmdl` files. Each is converted for\nthe other games, unless one of the same name is already there in the right format. `.glb` and\n`.gltf` models are not read yet.\n\nTo give an `.fmdl` a skeleton, add a `.skl` named after it. Models without one are taken to be on PES\n2021's.\n\nMetal materials converted for PES 2015 to 2017 reflect a built-in image. To replace it, add a texture\nnamed `env` (`env.png`) to the folder.\n\n**Your own `face.xml`**\n\nOn PES 2015 to 2017 faces are listed in a `face.xml`, which the Compiler writes from the models' names.\nPlayer folders can hold their own instead, and only the models and `.mtl` files it names are then\nused. The exception is the hair: `hair_high_win32.model`, `hair_d_win32.model` and `hair.mtl` are\npacked whether or not the xml lists them, because the game loads them by name. The xml names a\nfile of the folder as `./body.model`.\n\nPES 2018 to 2021 have no `face.xml`, but when the folder has a `.model` to convert, the Compiler\nfollows yours for them too: it converts only the `.model` files that the xml names, in the folder or in\n`Common`, each with the `.mtl` that its entry names. `hair_high_win32.model` and `hair.mtl` are used\nhere too when the xml doesn't list them. The `.fmdl` files of the folder are compiled as they would be\nwithout the xml. `hair_d_win32.model` is left out, because it is the hair of a player seen from far\naway, and those versions have no such model. Models that the xml lists only at a `level` other than 0\nare left out too, because PES 2017 doesn't show them up close.\n\n**Kits**\n\nKit folders can carry a label after their number (`p1 - Lakers`). They hold:\n\n- the textures: `kit`, `kit_back`, `kit_chest`, `kit_leg`, `kit_name`, and `kit_mask` for PES 2015 to\n  2017 or `kit_srm` for PES 2018 to 2021;\n- `config.toml`, the kit config;\n- `colors.txt`, the kit's two colors in the game's menus. Without it, `Full` exports take them from\n  the `kit` texture;\n- an empty file `icon_<N>` (`icon_7`) for the kit's icon in the menus, up to 23.\n\nTextures in `Kits/all` are used by every kit that lacks them.\n\nThe socks are laid out differently on the kits of PES 2015 to 2017 and of PES 2018 to 2021. If a kit\nwas drawn for the other games, add an empty file named `pre-fox` (drawn for PES 2015 to 2017) or\n`fox` (for PES 2018 to 2021) to its folder, and the socks are moved to where they belong.\n\n**Colors**\n\n`colors.txt` files hold one color per line, as `#c11200` or `193 18 0`, after a label if you like\n(`Shirt: #c11200`). The one at the export's root gives the team's colors, up to four. Colors it does\nnot give stay as installed.\n\n**Logo**\n\nThe logo can have any size: the Compiler makes the three the game needs from it. A `logo_small`\nimage beside it is used for the smallest.\n\nImages that are not square are fitted inside a transparent square. Name yours `logo_crop` to cut its\nsides off instead, or `logo_stretch` to stretch it.\n\n**Portraits**\n\nPortraits are images named by the player's number in `Portraits` (`05.png`, `05 - Bob.png`), or\nnamed `portrait` in his folder.\n\n**Custom collars**\n\n`Collars/collar_12.fmdl` replaces the game's collar 12, and every kit of the team wears it. Exports\ncan bring one collar each, and two teams cannot replace the same one. Collar 105 is taken.\n\nThe collar can also be a `.model`, without its `.mtl`. To work on PES 2018 to 2021 too, its materials\ncan only be named `uni_collar` and `uni_shirts`, as in the game's own collars. With any other name, the\ncollar is left out.\n\n**Hidden bodies (FPC)**\n\nTo hide a player's body, so that his own model takes its place, add an empty file `fpc_on` to his folder.\nEvery kit config of the team then gets the values this needs. The Compiler never takes them out\nagain: when the team stops using FPC, change them in the kit configs yourself.\n\nPlayers with `fpc_on` show the team's kit only if one of their models does, most often through a\ntexture that changes with the kit (`kitN` or `team_kit`). Clothes made as a `.model` for PES 2015 to\n2017 can also show it without naming such a texture. When none of a player's models shows the kit, the\nCompiler writes his star rating as 0, so that the pre-match screen, where members look at a kit\nwhile picking one, is more likely to show a teammate who wears it. Players with a `.copy` link\nkeep their rating. For any other player to keep his, put a minus before it in his `settings.toml`\n(`star_rating = -7`), but only on special occasions. The star rating exists from PES 2019 on.\n\n**Referees**\n\n`refs` exports hold their referees in `Players`, with the same shared folders as a team's. Their\n`players.txt` is required and gives each folder its slots, from 1 to 35: referees with more\nslots show up more often. A `ref_marker.dds` beside it (the cup's logo, say) is drawn on the\nground under every referee.\n\nThe referees go into a CPK of their own, which also holds their kits. The\n**Refs CPK name** setting names it.\n\n**For whoever compiles the cup**\n\nEach compile gathers the `notes.txt` of its exports into `teamnotes.txt` in the output folder.\n\nTwo folders you can add to the data folder change what the Compiler makes. The data folder is where the\napp keeps its settings: `data` beside `UTW.exe`, or `%APPDATA%\\unlimited-tool-works` if you chose your\nuser folder at the first start (`~/.config/unlimited-tool-works` on Linux).\n\n- `overrides` holds files that go in as they are, each at its path below that folder\n  (`overrides/common/etc/TeamColor.bin`). They win over the exports' own.\n- `templates` holds files that replace the Compiler's built-in ones:\n\n| File | Replaces |\n|---|---|\n| `TeamColor.bin`, `UniColor.bin` | The team and kit color files, when no installed CPK has them |\n| `UniformParameter18.bin`, `UniformParameter19.bin` | The kit config file, when no installed CPK has it (PES 2018, and PES 2019 to 2021) |\n| `placeholder_kit.dds` | The texture of a kit that has none |\n| `kit_mask.dds` | The mask of a kit that has none, on PES 2015 to 2017 |\n| `body.skl` | The skeleton of boots and hair that have none |\n| `face_diff.bin`, `fcl_hair_sim.fclo` | The same files of a face that has none |\n| `dummy.model`, `dummy.mtl` | The invisible neck of a PES 2015 to 2017 face that has none |\n| `env.dds` | The image converted metal materials reflect |\n| `uniform.mtl` | The materials a `.model` collar is read with |\n| `DpFileList.bin` | The cup's official list of CPKs |\n| `placeholder.cpk` | The empty CPK written for an entry of that list that has none |\n| `referees_fox/`, `referees_prefox/` | The files of the referees CPK, each at its path in it (PES 2018 to 2021, and PES 2015 to 2017) |\n\nThe team colors, kit colors and kit configs build on those of the CPKs that `DpFileList.bin`\nlists before the one being compiled, and in Cup DLC mode on those of the bins CPK\ninstalled in the game, so the teams this compile does not touch keep theirs.\n\n**Exports in the old format**\n\nExports in the old format are not compiled. In the window, click **Upgrade** on the export's row: the\nexport moves to the `old_exports` folder beside the app, and the Export upgrader opens. Click\n**Upgrade** there too. The upgraded copy goes into the exports folder, so it then has a row of its\nown here. To upgrade it without the window, see **Running from a terminal** in the Export upgrader's\nchapter.\n\n**Two exports of one team**\n\nWhen two exports are for the same team, neither is compiled. In the window, click **Disable** or\n**Move to unused** on the row of the one you don't want. **Enable** brings a disabled one back.\n",
          "slug": "exports",
          "title": "What goes in an export"
        },
        {
          "body": "**Cells**\n\nThe team's name has the messages about the whole export, its logo and its shared folders.\n\nThe strip at the foot of a kit's cell is its icon in the game's menus, in the kit's two colors. For\nkits without a `colors.txt`, it shows after a compile.\n\nPoint at a cell to see its messages. Clicking it keeps their window open while you fix something, and\nEsc closes it. Double-clicking it opens its folder, or shows where the export's `.zip` or `.7z` is.\n\nWhen someone else made the export, click its team's name, then **Copy messages**, and send them\nwhat you copied.\n\n**After a compile**\n\n- Red cells were compiled, but their errors may have left some files out.\n- In cells with only a red outline, a whole model or folder was left out.\n\nThe cells' messages say what is missing.\n\n**Compiling only some exports**\n\n- For one export, right-click its team's name and click **Compile only this export**.\n- To leave some out, open the menu beside Compile, click **Show the compile column** and untick\n  them. They are ticked again when you hide the column or close the app.\n\nThe CPK that **Compile** makes then holds only the exports you compiled, and takes the place of the\none in the game: the teams you left out are not in it.\n\n**Your save**\n\n**Compile** and **Compile for sideloading** also change your save, because that is where the game\nkeeps how the players look and which boots and gloves they wear. The save you had is kept beside it,\nwith `.bak` added to its name.\n\n**Changes made in PES**\n\nWhen you change players in PES's Edit mode, the next compile writes over the changes that their\nexports have another value for. A notice says how many players have such changes, and its **Show**\nlists them, with each setting's value in the export and in PES. While you can still keep any of\nthem, **Bring in PES edits** stands beside Compile and opens the same list. To keep changes, tick\nthem and click **Bring into the exports**, which writes them into the players' `settings.toml` and\n`ingame_face.toml`.\n\n**Compile** first lists the changes that it would write over, when you can still keep any of them.\nTick the ones to keep and click **Bring in and compile**, or click **Compile without them**.\nLooking for the changes takes a few seconds for each `.7z` export with changed players.\n\nCompiles started by `quick_compile.bat` write over the changes without asking. If the list is open\nwhen one would start, it says that a compile is waiting, and closing it starts that compile.\n\nTwo kinds of changes start unticked: settings that you changed in the export too since the last\ncompile, marked \"changed in both\", and those of players who share their folder with others, who\nwould get them too.\n\nChanges with no box can't be brought in, and the table says why. Here is what you can do about two of\nthe reasons:\n\n- **In an archive**: unpack the `.zip` or `.7z` into a folder, and take the archive out of the exports\n  folder.\n- **no ingame_face.toml**: PES draws the in-game face and hair only for players whose folder has that\n  file. If the player should wear them, add an empty file with that name to his folder, unless the\n  folder has a face model, a link to one, or a `.copy` link.\n\n**`quick_compile.bat`**\n\nDouble-click it, beside `UTW.exe`, to open this window and compile every export at once. With\n**Close after quick compile** on in the settings, the window then closes by itself, unless something\nwent wrong or the compile warns that it wrote over changes in the save. On Linux,\n`./utw --gui compiler compile` does the same.\n\n**Sideloading**\n\nIt is for trying a change while the game runs, when a compile cannot replace the game's CPKs. The menu\nbeside Compile has it as **Compile for sideloading**. It empties the game's `livecpk` folder, then\nwrites loose files into it.\n\nThe game reads them only through FoxDen (PES 2018 to 2021) or Sider (PES 2017). Sider needs a\n`cpk.root` line for `livecpk` in its `sider.ini`.\n\n**Sizes**\n\nPlayers' sizes include the shared models they wear, and kits' sizes the files they take from\n`Kits/all`.\n",
          "slug": "window",
          "title": "The window"
        },
        {
          "body": "The Compiler runs from a terminal opened in the folder that holds `UTW.exe`:\n\n```text\n.\\UTW compiler check [exports-root] [--export <path>]...\n.\\UTW compiler compile [exports-root] [--mode normal|test|sideload] [--export <path>]...\n    [--no-deploy] [--edit-mode-closed]\n.\\UTW compiler upgrade-dpfl [--yes]\n```\n\n`check` reports what is wrong in your exports and writes nothing. `compile` also builds them into\na CPK and installs it into the game's `download` folder. The CPK you had is kept until the new one\nis complete.\n\n**Which exports a run reads**\n\nBoth commands read every export in the exports folder of the settings, or in `exports-root` when you\ngive one. `--export` limits the run to one export, which can be anywhere, and can be repeated. The CPK\n`compile` builds then holds those exports alone.\n\nTo leave an export out, add an empty file named `NO_USE` at its root. A folder named `unused` in\nthe exports folder is skipped too.\n\n**`--mode` and `--no-deploy`**\n\n- `--no-deploy` leaves the CPK in the output folder.\n- `--mode sideload` is for trying a change while the game runs. It writes loose files into the game's\n  `livecpk` folder, replacing what was there, for FoxDen (PES 2018 to 2021) or Sider (PES 2017) to\n  load.\n- `--mode test` shows what the compiler made of each export, as loose files in the output folder's\n  `test_output`.\n\n**`upgrade-dpfl`**\n\nIt installs the cup's official `DpFileList.bin`, the list of the CPKs the game loads. Without `--yes`\nit only prints what it would do:\n\n- rename the CPKs of an older DLC to their official names;\n- write an empty CPK for each one the list has and the folder does not, because the game loads none\n  of them when one is missing;\n- replace the list, keeping yours as `DpFileList.bin.bak`.\n\nCPKs that the official list has no place for are named, and the game no longer loads them.\n\n**The aesthetics patch and your save**\n\n`compile` also writes `aesthetics_patch.toml` in the output folder. It holds what the game keeps in\nthe save and not in the CPKs: each player's appearance and motions, from his `settings.toml` and\n`ingame_face.toml`, the ID his `.copy` link names, and the IDs of his boots and gloves. An empty\nfile named `write_names` at an export's root adds the players' names.\n\nAfter an install, or with `--mode sideload`, the patch is applied to your save, and the save you\nhad is kept beside it with `.bak` added to its name (`EDIT00000000.bak`, or `EDIT.bin.bak` on PES\n2015). To apply it to another save, use `.\\UTW save-editor apply-patch`. When no save is found, the\nwindow's log says so in a line that ends in **Apply in Save editor**. Click it, open your save in\nthe Save editor if none is open, click **Apply**, then click **Save** in the File menu.\n\n`compile_record.toml`, in the output folder, notes what your compiles left in your save, so that the\nnext one can warn you when it writes over something changed there since, in PES's Edit mode for\nexample. You can leave that file alone.\n\nWhile that PES version is running and the savefile is its own save (`EDIT00000000`, `EDIT.bin` on\nPES 2015, in its folder under `Documents\\KONAMI`), close its Edit mode and add\n`--edit-mode-closed`: leaving Edit mode can write the game's own copy over the\nsave. The next time you open Edit mode it reads the new save, with no need to restart the game.\nSavefiles at any other path are written without the flag.\n\n**Settings**\n\nThese are in the settings file (`settings.toml` in the data folder):\n\n| Setting | What it does |\n|---|---|\n| `cpk_name` | The name of the CPK `compile` builds |\n| `output_folder_path` | Where it is built |\n| `savefile_path` | The save the patch is applied to. `auto` takes the newest one of the PES version you compile for, under `Documents\\KONAMI` |\n| `pass_through` | `true` keeps most folders and files with errors instead of leaving them out |\n| `strict_file_type_check` | `false` allows files of any type in an export |\n| `teams_list_path` | The list of the teams and their IDs |\n| `refs_cpk_name` | The name of the referees' CPK |\n| `multicpk_mode` | `true` builds the whole cup's DLC, as several CPKs |\n| `bins_cpk_name` | With `multicpk_mode`, the CPK of the files every team shares and of `overrides` |\n| `teams_cpk_name` | With `multicpk_mode`, the CPKs the teams go into: `teams` fills `4cc_41_teams.cpk`, then `4cc_42_teams.cpk` and so on |\n| `cpk_part_max_size` | The size in bytes at which the next of those CPKs is started |\n| `dds_compression` | Whether `.dds` files are compressed, for a smaller CPK on PES 2015 to 2017. `auto` does it with `multicpk_mode` |\n\n**Exit codes**\n\n| Code | Meaning |\n|---|---|\n| 0 | No errors. |\n| 1 | Finished, with an error reported. |\n| 2 | The command line or a setting is wrong, and nothing ran. |\n| 3 | The run stopped early. |\n",
          "slug": "command-line",
          "title": "Running from a terminal"
        }
      ]
    },
    {
      "id": "save-editor",
      "messages": [
        {
          "code": "team_exported",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "`export-toml` wrote one team's file."
        },
        {
          "code": "import_key_not_in_version",
          "effect": "The key is dropped from the import, and the rest of the import is written.",
          "severity": "Warning",
          "when": "The team file, from another PES version, holds a key the save's version does not store (an edit flag counts only when set)."
        },
        {
          "code": "import_value_not_encodable",
          "effect": "The value is written as off (a playing style as None), and the rest of the import is written.",
          "severity": "Warning",
          "when": "The team file holds a value the save's version cannot store: an instruction or a playing style it lacks."
        },
        {
          "code": "import_value_capped",
          "effect": "The value is replaced (the shirt number by the highest, the motion by the last, the face type by 0, the skin by light), and the rest of the import is written.",
          "severity": "Warning",
          "when": "The team file holds a value outside what the save's version offers: a shirt number above its highest, or, in a file from another PES version, a face type above its cap, a motion above its last, or a skin colour it lacks."
        },
        {
          "code": "import_slot_empty",
          "effect": "The player is skipped, and the rest of the import is written.",
          "severity": "Warning",
          "when": "The team file holds a player for a roster slot the team leaves empty."
        },
        {
          "code": "import_text_cropped",
          "effect": "The text is cut to fit, and the rest of the import is written.",
          "severity": "Warning",
          "when": "The team file holds a name or shirt name longer than the save's version has room for."
        },
        {
          "code": "patch_team_applied",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "`apply-patch` found the team in the save and wrote at least one of its patch players."
        },
        {
          "code": "patch_team_not_in_save",
          "effect": "The rest is written, and the command exits 1. When `--out` is the same file as `--base` and the save holds none of the patch's players, the save is left as it was.",
          "severity": "Error",
          "when": "`apply-patch` could not find a team with this id in the save, so its players were not looked at."
        },
        {
          "code": "patch_player_not_in_save",
          "effect": "The rest is written, and the command exits 1. When `--out` is the same file as `--base` and the save holds none of the patch's players, the save is left as it was.",
          "severity": "Error",
          "when": "`apply-patch` could not find a player with this id in the save."
        },
        {
          "code": "texport_imported",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "`import-texports` imported the file onto the team with the same ID."
        },
        {
          "code": "texport_team_not_in_save",
          "effect": "The file is left out, and the command exits 1. When `--out` is the same file as `--base` and no team was imported, the save is left as it was.",
          "severity": "Error",
          "when": "The file is of a team that the save does not have."
        },
        {
          "code": "texport_team_twice",
          "effect": "None of them is imported, and the command exits 1. Take the wrong ones out of the folder and run the command again.",
          "severity": "Error",
          "when": "Several files in the folder are of the same team."
        },
        {
          "code": "texport_not_imported",
          "effect": "The file, or the subfolder with all that is in it, is left out, and the command exits 1. The line says what is wrong. If it says `not a recognized texport` and the file is a zip, unpack it and take the zip out of the folder. If it is no zip, ask whoever sent it for another copy.",
          "severity": "Error",
          "when": "A file or subfolder could not be opened, or a file is named as a Texport but is damaged or still zipped, or holds something that the save cannot take, such as a manager that another team has."
        },
        {
          "code": "texport_other_file",
          "effect": "The file is passed over. If it is a zip that holds a Texport, unpack it and run the command again. If it should have been a Texport, ask whoever sent it for another copy.",
          "severity": "Warning",
          "when": "The folder holds a file that is not a Texport, such as a readme or a save."
        },
        {
          "code": "player_diff",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "`diff` lists one field of a player who is in both saves, old value to new."
        },
        {
          "code": "player_only_in",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "`diff` found a player who is in one save alone."
        },
        {
          "code": "teams_list_added",
          "effect": "The change is merged into the list, which is written only with `--yes`.",
          "severity": "Info",
          "when": "`export-teams-list` found a team in the save that the list lacked, and appended it or put it into a placeholder's slot."
        },
        {
          "code": "teams_list_overridden",
          "effect": "The change is merged into the list, which is written only with `--yes`.",
          "severity": "Info",
          "when": "`export-teams-list` found a name in both the save and the list, and gave it the save's id."
        },
        {
          "code": "teams_list_unresolved",
          "effect": "The other changes are written with `--yes`, and the command exits 1.",
          "severity": "Error",
          "when": "`export-teams-list` dropped a change because two teams would then share one id in the merged list."
        },
        {
          "code": "teams_list_name_duplicate",
          "effect": "The team is left out, and the command exits 1. Rename one of them in the save to keep both.",
          "severity": "Error",
          "when": "`export-teams-list` left a team of the save out because an earlier team has the same name, upper and lower case aside, and the list can hold a name once."
        },
        {
          "code": "teams_list_kept",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "`export-teams-list` reports how many rows ended unchanged."
        },
        {
          "code": "teams_list_written",
          "effect": "Nothing to do.",
          "severity": "Info",
          "when": "`export-teams-list` wrote the merged list."
        },
        {
          "code": "teams_list_not_written",
          "effect": "Run it again with `--yes` to write the list.",
          "severity": "Info",
          "when": "`export-teams-list` ran without `--yes`, so it printed the summary only and left the file untouched."
        },
        {
          "code": "teams_list_read_only",
          "effect": "Nothing is written, and the command exits 1.",
          "severity": "Error",
          "when": "`export-teams-list --yes` could not write the file into the data folder, because none is chosen yet or it cannot be written to."
        },
        {
          "code": "aatf_violation",
          "effect": "Violations that count as errors make the command exit 1, while warnings alone leave it at 0.",
          "severity": "Error or Warning",
          "when": "`check-aatf` found one rule the team breaks under the ruleset."
        },
        {
          "code": "aatf_check_failed",
          "effect": "The other teams are still checked, but the command exits 1.",
          "severity": "Error",
          "when": "`check-aatf` could not check the team, because the ruleset's check itself failed on it."
        },
        {
          "code": "aatf_ruleset_gone",
          "effect": "The official ruleset built into Unlimited Tool Works is checked instead. Pick the cup's rules again in the dropdown on the Save editor's toolbar.",
          "severity": "Warning",
          "when": "`check-aatf` ran without `--rules`, and the ruleset picked last in the Save editor is gone from the data folder or no longer loads."
        },
        {
          "code": "fpc_inners_break_hiding",
          "effect": "Take the inners off.",
          "severity": "Error",
          "when": "The player wears inners under a hidden body, which breaks the hiding."
        },
        {
          "code": "fpc_undershorts_break_hiding",
          "effect": "Take the undershorts off.",
          "severity": "Error",
          "when": "The player wears undershorts under a hidden body, which breaks the hiding."
        },
        {
          "code": "fpc_taping_shows_pieces",
          "effect": "Some custom setups do this on purpose. If yours does not, take the taping off.",
          "severity": "Info",
          "when": "The player wears wrist or ankle taping under a hidden body, so the taped pieces still show."
        },
        {
          "code": "fpc_gloves_checkbox_winter_gloves",
          "effect": "Set Outfielder gloves to Off, or give the player a gloves ID, if that is not wanted.",
          "severity": "Warning",
          "when": "Outfielder gloves is Worn in winter with Gloves ID 0, so the player wears winter gloves in winter conditions."
        }
      ],
      "title": "Save editor",
      "topics": [
        {
          "body": "The Save editor's batch commands run from a terminal opened in the folder that holds `UTW.exe`.\n`<save>` is the `EDIT00000000` file of your PES save folder (`EDIT.bin` on PES 2015), or a copy\nof it.\n\n```text\n.\\UTW save-editor export-toml <save> --team <id> --out <file>\n.\\UTW save-editor export-toml <save> --all-teams --out-dir <folder>\n.\\UTW save-editor import-toml <team.toml> --base <save> --out <save> [--edit-mode-closed]\n.\\UTW save-editor import-texports <folder> --base <save> --out <save> [--gameplan]\n    [--edit-mode-closed]\n.\\UTW save-editor apply-patch <aesthetics_patch.toml> --base <save> --out <save>\n    [--edit-mode-closed]\n.\\UTW save-editor diff <first save> <second save> [--aesthetics | --gameplay] [--json]\n.\\UTW save-editor check-aatf <save> [--teams <list>] [--rules <file|name>]\n.\\UTW save-editor export-teams-list <save> [--yes]\n.\\UTW save-editor unpack-session <session zip> <folder>\n```\n\n**Writing a save**\n\n`--base` is the save a command reads and `--out` the one it writes, which can be the same file. The\nfile that was at `--out` is kept beside it as `<file>.bak`.\n\nWhen `--out` is the game's own save (`EDIT00000000`, `EDIT.bin` on PES 2015, in its folder under\n`Documents\\KONAMI`) and the game is running, close its Edit mode and add `--edit-mode-closed`:\nleaving Edit mode can write the game's own copy over the save. The next time you\nopen Edit mode it reads the new save, with no need to restart the game. Writing to any other file needs\nno flag.\n\n**Teams as Team TOML files**\n\n`export-toml` writes everything the save holds about a team: names, colors, tactics and players.\n`--all-teams` writes every cup team (IDs 701 to 920) to a file of its own.\n\n`import-toml` writes such a file onto the team its `[team] id` names. What the file leaves out stays as\nthe save has it, so one holding only `[team] id` and `[players.03] name = \"Snuffy\"` renames one player.\nFiles from another PES version are converted, and each value that had to change is listed.\n\n**`import-texports`**\n\nIt imports all the team files that managers exported from the game (Texports) in one go. Put them in a\nfolder, or in subfolders of it, under any name. Each file goes onto the team of the save that has the\nsame ID, even when their names differ. With `--gameplan` only the tactics are imported, and the players,\nnames and looks stay as the save has them.\n\nFiles that can't be imported are left out and listed with the reason. When several files are of the same\nteam, none of them is imported: take the wrong ones out of the folder and run the command again. Files\nfrom another PES version are converted, and each value that had to change is listed.\n\n**`apply-patch`**\n\nIt applies the `aesthetics_patch.toml` the Compiler writes, which holds the compiled players' looks,\nmotions, and boots and gloves IDs.\n\n**`diff`**\n\nIt lists what differs between two saves of the same PES version, for the players of the cup teams.\n`--aesthetics` shows only the players' looks, and `--gameplay` only the rest. `--json` is for scripts to\nread.\n\n**`check-aatf`**\n\nIt checks the cup teams, or those of `--teams` (`701,705-710`), against the rules picked on the Save\neditor's toolbar. `--rules` names other ones: a rules file, or a built-in ruleset (`dbc7`, `vgl27`).\n\n**`export-teams-list`**\n\nIt adds the save's cup teams named like `/co/` to `teams_list.txt` in the data folder, where the\nCompiler looks up the teams' IDs. Without `--yes` it only prints what would change.\n\n**`unpack-session`**\n\nProblem reports saved with Include earlier sessions ticked hold each of those sessions as a zip in\ntheir `sessions/` folder. Extract the zip you want from the report first, then give it to\n`unpack-session`. The files the session read go into `<folder>/inputs/`, and those it wrote into\n`<folder>/outputs/`.\n\n**Exit codes**\n\n- 0 when the command did its work;\n- 1 when it did, and reported an error;\n- 2 when it was refused and nothing was written;\n- 3 when a write failed.\n",
          "slug": "command-line",
          "title": "Running from a terminal"
        },
        {
          "body": "**What the list shows**\n\nOnly the cup's teams are listed (ids 701 to 920), with the players on their rosters. Saves\nmade from the game's own data also hold its clubs and national teams: they stay in the save\nexactly as they are.\n\nPage Up and Page Down move to the previous or next team's row, or seven rows at a time when\nonly one team is listed.\n\n**The save's PES version**\n\nThe editor reads a save's PES version from the file itself, so the sidebar's version box\nstays empty here.\n\n**Reordering a team**\n\nWith the filter box empty, drag a player row onto another row of his team to move him to\nthat slot. The shirt number and the in-game face and hairstyle belong to the slot, so they\nstay where they were, but his skin and iris colors move with him.\n\n**Saving while the game runs**\n\nWhile the game is running, Save and Save as ask first when they write its own save,\n`EDIT00000000` (`EDIT.bin` on PES 2015) in its folder under `Documents\\KONAMI`. If the game's Edit\nmode is open, leave it first, because leaving it can make the game write its own save. **Reload and\nSave** then reads that save again, with what the game wrote, and saves it with your changes added.\nUnder Save as from another file it is still the game's save that is read: only the changes you\nhave not saved yet are added, not the rest of that file. Where you changed the same thing in both,\nyour change here wins.\n\n**Saving after a compile**\n\nCompiling writes the players' looks into a save, which may be the one you have open. Save then\nreads the file again and adds your changes, so the new looks stay. Where you changed the same thing\nin both, your change here wins.\n\n**Editing several players**\n\nCtrl+click on a player row adds it to the selection or takes it out. Your edits then reach\nevery selected player:\n\n- Numbers they do not share are greyed out, because there is no one value to show.\n- Choices they do not share are blank. Picking one writes it to all of them.\n- Skills and COM playing styles that only some of them hold show a mixed mark in their\n  checkbox. The first click takes the card from all of them, and the next click gives it to\n  all of them.\n\n**The Squad screen**\n\nCards, in the Show row, picks how the cards show: All gives each card a column with a box to\ntick, Owned lists each player's own cards by name, and Short does the same with short names,\nthe full name showing when the pointer rests on one.\n\nGold, silver and bronze outlines round the registered positions show the players' medal tiers under the\nactive ruleset.\n\nThe table works like a spreadsheet:\n\n- Shift with an arrow key, Shift+click or a drag selects a block of cells. What you type goes\n  into each of them that can take it.\n- Space ticks or clears the selected cards while Cards shows All.\n- Enter or a double-click on a registered position or a playing style opens its list.\n- Ctrl+click adds a cell to the selection or takes it out, and Ctrl with a drag adds a\n  block, so cells in different rows and columns can be selected together. What you type,\n  Space, a pick from a list and a click on a selected card's box reach each of them that\n  can take it. Enter keeps them selected; any other plain click on a cell, an arrow or Tab\n  ends them.\n- Clicking the empty space below or beside the rows clears the selection.\n- Players of the team shown here that were selected together on another screen come as\n  their cells in one column.\n\nClicking a heading, `#` and `Name` aside, sorts the rows here, not in the save. The third click\nbrings back the roster's order.\n\n**Copy and paste**\n\nOn the Squad screen, Ctrl+C copies the active cell, and Ctrl+V pastes into every selected cell\nthat can take the value.\n\nOn the other screens, Ctrl+C copies the selected row, and Ctrl+V pastes it onto another row of\nthe same kind, or onto every selected player: player rows copy the player's stats (the ones\n**Copy/swap stats** lists in **The Player menu**), and team rows copy the team's Gameplan.\n\nTo copy one preset or formation alone, click its button on the **Gameplan** screen before\npressing Ctrl+C, and the button of the one to paste over before pressing Ctrl+V.\n\nYou can also paste into another save, even one of another PES version.\n\n**Live AATF**\n\nOn the tactics pitch, players fielded at a position they are not rated A at have their portrait\ncrossed out while **Live AATF** is on.\n",
          "slug": "window",
          "title": "The window"
        },
        {
          "body": "**Cards used**\n\n**Cards used** counts the non-free cards the player holds: the skills and COM\nplaying styles that count against his tier's limit under the AATF rules in use\n(the ruleset picked in the dropdown on the toolbar).\n\nTo add a cup's own rules, pick **Import rules file…** at the bottom of that\ndropdown and choose the cup's `.4ccrules` file. When the cup sends a corrected\nfile, import it the same way: it replaces the earlier import with the same file\nname or the same name in the list.\n\n**Tricks and Free cards**\n\nWhen the AATF rules in use set some cards apart, a second skills panel stands\nbetween Skills and COM playing styles. **Tricks** holds the ruleset's tricks, which\nits free trick allowance usually covers. Rulesets without tricks show **Free\ncards** instead, the skills that are free for this player.\n\nSome of these are free for certain players only, such as Captaincy for the captain.\nOn everyone else they stand under Skills, where they count toward the limit.\n\nWith several players selected, Free cards holds the skills that are free for all\nof them. On the **Squad** screen it holds those that are free for every player\nunder the rules.\n",
          "slug": "abilities",
          "title": "Abilities & Skills"
        },
        {
          "body": "**When it is locked**\n\nPlayers' looks can belong to their team's export. The Compiler then writes those\nlooks into the save through the aesthetics patch, so hand edits here would be\nsilently overwritten the next time the team is recompiled or patched.\n\nCups whose looks are compiled from exports turn on the **Aesthetics from\nexports** setting, in the Save editor's Settings section, which locks this\nscreen and every other control that writes the look, such as the Team menu's FPC\nitems. The setting is off by default, for the cups whose looks live in the save.\n\n**Edit aesthetics anyway**, the checkbox at the top of the Appearance screen while\n**Aesthetics from exports** is on, unlocks the controls that write the look until the\nprogram is closed, for the cases the lock does not cover: a team with no export, or a\ncup-night fix when recompiling is not an option.\n\n**Full Player Customization**\n\nThe reading beside the **Hide default body** and **Show default body** buttons says\nthat the body is hidden when the player's boots ID is the hide ID from Settings\n(55 unless changed) or his skin is Custom.\n\nFor players hidden by their model's own boots ID, such as one the Compiler gave them,\nit says \"The default body is currently shown\", because the save cannot tell that their\nmodel hides them. The strip settings that would interfere with the hidden body\nare then not listed here either: the Compiler reports them for a compiled team.\n\nChanging the hide ID in Settings rewrites no save. For players hidden with the old ID\nthe reading is then \"The default body is currently shown\", and Show default body leaves\ntheir ID alone (it is no longer the hide ID).\n",
          "slug": "appearance",
          "title": "Appearance"
        },
        {
          "body": "**Team colors**\n\nTeam colors are three numbers from 0 to 63, as the game's Create Colour editor shows\nthem. The color picker's square, hue slider, hex field and recent colors can pick colors the\nsave cannot hold exactly; the color written is then the nearest one it can.\n\n**The Team menu's flags**\n\n- **Set edited flag** marks every player of the team as edited.\n- **Clear visual flags** clears the face, hair, physique and strip edit flags on\n  every player of the team.\n\n**Importing a team file**\n\n**Import / export team file…** in the Team menu imports the sections you tick:\n\n- **Stats** (abilities, skills, height and the like, and the team's name, short\n  name, manager, stadium and rivals);\n- **Aesthetics** (names, shirt numbers, nationality and age, the look and every\n  motion, and the team's colors, banners and kits);\n- **Gameplan** (the lineup, the set-piece takers and captain, the players who\n  join the attack, the automatic settings' substitution, offside trap, preset\n  change and attack/defence levels, the three presets, and the game's Auto Lineup\n  Select, on PES 2017 and later, and Switch Preset Tactics, on PES 2019 and later).\n",
          "slug": "team",
          "title": "The team view and the Team menu"
        },
        {
          "body": "**Hide and Show default body**\n\nThe Player menu's FPC entry, **Hide default body (Enable FPC)** or **Show default\nbody (Disable FPC)** (Ctrl+I), follows the Appearance screen's reading. For players\nhidden by their model's own boots ID that is \"The default body is currently shown\",\nso for them the entry hides the body again. **Show default body** on the Appearance\nscreen does not show their default body either: it keeps a model's own boots ID.\n\n**Copy/swap stats**\n\nHeight, weight, every ability, form, injury, weak foot, positions, playing style,\nskills and COM styles, stronger foot (and hand, from PES 2020), and the gameplay edit flags move\nwith the stats. Names, nationality, age, every motion, the star rating and playing\nattitude, and every appearance field stay as they are.\n\nWhile the window is open, a plain click on a player row in the list sets the Destination\nto that player, so you can copy one player's stats onto several others with a\nclick on each and **Copy**.\n\n**Generating a player folder**\n\n**Generate settings.toml…** and **Generate in-game face…** write the selected\nplayer's look to a player folder of your choice, for a team moving its looks from\nthe save into its export. `ingame_face.toml` holds his in-game face (iris color,\nface and hair) and `settings.toml` holds the rest. The save cannot say which players\nwear the in-game face, so generate `ingame_face.toml` only for those who do.\n\nWhen the folder already holds a `settings.toml`, its comments stay while the\nvalues become the player's. `ingame_face.toml` is written whole.\n",
          "slug": "player",
          "title": "The Player menu"
        },
        {
          "body": "**The roster sheet**\n\n**Output rosters to TSV…** writes the sheet members paste into a spreadsheet to\ncheck a cup's teams.\n\n**Fix database**\n\n**Fix database** repairs the cup's teams and their players, and leaves the game's own\nteams as they are:\n\n- on PES 2015 to 2018, it clears the base-copy flag of a player who copies nobody (later\n  games' records have no such flag);\n- it clears the face, hair, physique and strip edit flags on every cup player;\n- on PES 2017, it also clears every team's strip flag and resets the kit slots to\n  their defaults.\n",
          "slug": "savefile",
          "title": "The Savefile menu"
        },
        {
          "body": "**The pitch**\n\nThe number on a player's badge is his overall at the position he plays there. A\ngold, silver or bronze outline round the badge names his medal tier under the\nactive ruleset.\n\n**Dragging a player**\n\nThe player you drag takes the position the game's own editor would give him there,\nwhich can depend on his ratings: the spot offers up to two positions and he takes\nthe one he rates higher at. The pitch stays lit only where he is rated A or B.\n\nDropping him on another starter, or right beside one, trades their places and\npositions in the formation on screen alone: the preset's other two formations and the other presets keep\ntheirs. The goalkeeper's place can't be taken this way. To swap two starters everywhere, drag one's\nrow onto the other's in the list under the pitch instead.\n\nBench players dropped on a starter take his place and every job he held (set\npieces, joining the attack, instruction targets). The captain stays who he was.\n\n**Moving a player a step at a time**\n\nClick a player on the pitch to open his details. The arrow keys then move him one step at a\ntime, as the arrows beside **X** and **Y** do.\n\n**When the cup allows illegal formations**\n\nSome cups play a patched game that keeps any formation, and their ruleset says\nso (the Ruleset editor's **Illegal formations allowed (Whack Patch)** box; 4cc\nAutumn 26, Tag Team Cup 7 and Divegrass Before Christmas 7 among the built-in\nrulesets). While such a ruleset is active:\n\n- the player you drag keeps his own position wherever you let go;\n- he can stand on any row, the goalkeeper's area included;\n- dropped on another starter he lands there, beside or on him, and nothing is\n  traded;\n- his details offer every outfield position;\n- both columns of **Advanced instructions** list every instruction.\n\n**Tight Marking**\n\nTight Marking is never offered under **Advanced instructions**, because it marks an\nopponent and is set during a match, not here.\n\n**Copy and swap**\n\n**Copy/swap** beside the presets moves a whole preset, man marking included, and the one\nbeside the formations moves a formation's eleven slots. Neither touches the starting eleven.\n",
          "slug": "tactics",
          "title": "The Tactics editor"
        }
      ]
    },
    {
      "id": "ruleset-editor",
      "messages": [
        {
          "code": "rules_finding",
          "effect": "Fix the file in a text editor and run it again.",
          "severity": "Error",
          "when": "`validate`: the rules file does not load."
        },
        {
          "code": "logic_updated",
          "effect": "The checking code is replaced with this build's; the old file is kept beside it as a .bak copy.",
          "severity": "Info",
          "when": "`update-logic`: the file's checking code was an older official version than this build's."
        },
        {
          "code": "logic_already_current",
          "effect": "The file is left as it was.",
          "severity": "Info",
          "when": "`update-logic`: the file already carries this build's checking code."
        },
        {
          "code": "summary_written",
          "effect": "The file it replaced, if there was one, is kept beside it as a .bak copy.",
          "severity": "Info",
          "when": "`summary -o`: the file's readable rules text was written."
        }
      ],
      "title": "Ruleset editor",
      "topics": [
        {
          "body": "The Ruleset editor's commands run from a terminal opened in the folder that holds\n`UTW.exe`. Rules files (`.4ccrules`) hold what a cup's teams are checked\nagainst: tiers, stat targets, heights, cards and special rules, plus the code that runs\nthe check.\n\n```text\n.\\UTW ruleset-editor validate <file>\n.\\UTW ruleset-editor update-logic <file>\n.\\UTW ruleset-editor summary <file> [-o <out>]\n```\n\n`validate` checks that a rules file loads: the text parses, the rules hold together (no\nempty names or doubled ids, every id named exists, the tier counts fit the squad, the\nheight brackets ascend), and the checking code runs on a sample team. It prints nothing for\nfiles that pass, and one `rules_finding` line per problem for those that fail. The line\ngives a line and column when the text is broken, or the entry that broke a rule (a path\nlike `tiers[2].free.tricks`).\n\n`update-logic` replaces a file's checking code when it is an older official version, and\nkeeps the old file as `<file>.bak`. Until you run it, the file keeps working as it is. Files\nwhose checking code was edited by hand are refused: replacing it would discard someone's\ncode. Files that do not load are refused as well; run `validate` on them to see why.\n\n`summary` prints the ruleset as readable rules text, ready to post as an invitational's\nrules. With `-o` the text is written to a file instead, and the file it replaces is kept as\n`<out>.bak`. To compare two rules files, run `summary` on each and diff the outputs.\n\nEach command ends with an exit code scripts can test: 0 when it did its work, 1 when it\ndid its work but reported an error, 2 when it was refused before writing anything, 3\nwhen a write failed.\n",
          "slug": "command-line",
          "title": "Running from a terminal"
        },
        {
          "body": "The Ruleset editor's window builds an AATF ruleset and saves it as a `.4ccrules` rules\nfile, which the Save editor can check teams against.\n\nIt can't edit everything yet. The tiers' conditions, the team settings, the special rules, the\nheight brackets, the card groups and the suggestions are still written in the rules file\nitself, with a text editor. The window keeps what the file holds of them when it saves.\n",
          "slug": "window",
          "title": "The window"
        }
      ]
    },
    {
      "id": "export-upgrader",
      "messages": [
        {
          "code": "no_old_export",
          "effect": "Nothing is written.",
          "severity": "Error",
          "when": "The input holds nothing an old export holds: no Team Note, none of the old format's folders, no `refs.txt` or `refs list.txt`."
        },
        {
          "code": "already_upgraded",
          "effect": "Nothing is written. The Compiler reads it as it is: put it in the exports folder.",
          "severity": "Error",
          "when": "The export is already in the UTW format."
        },
        {
          "code": "refs_txt_missing",
          "effect": "Nothing is written.",
          "severity": "Error",
          "when": "A `refs` export has neither `refs.txt` nor `refs list.txt`, so it holds no roster to migrate."
        },
        {
          "code": "export_extract_failed",
          "effect": "Nothing is written. If the message names a file or a folder of the export, give it a name that Windows allows, or rename the folder above it whose name is refused. Otherwise pack the archive again, or unpack it into a folder and upgrade the folder.",
          "severity": "Error",
          "when": "The archive (`.zip` or `.7z`) cannot be opened, or a name inside it cannot be used. The upgrader first takes out what Windows does not allow in a name (a `?`, a space at the end). It then refuses names with nothing left, files that end up with the same name, and paths that lead outside the archive. Exports that are folders keep their names, so on Linux they are refused for any name that Windows does not allow."
        },
        {
          "code": "save_team_name_repeated",
          "effect": "The first team of that name in the save's order is used; the later one is left out.",
          "severity": "Warning",
          "when": "The save holds the export's team name on a later team too."
        },
        {
          "code": "unmigrated_content",
          "effect": "It is not migrated, and the run is not clean, so nothing is written. Fix it in the input and upgrade again.",
          "severity": "Error",
          "when": "Content of the input that reached the game, or was clearly meant for it, but that the migration does not carry into the output. Examples: two files or folders claiming one place (a second face folder of one slot, two portraits of one), a whole folder under a name the old format refuses, a Team Note entry whose colors do not read, a kit config that does not decode. \"Fixing unmigrated content\" in this tool's help lists the causes."
        },
        {
          "code": "migration_clean",
          "effect": "The upgraded export is written.",
          "severity": "Info",
          "when": "The upgrade of this export is clean: no finding is an Error, and nothing was left out that shows in game. Leftovers, `.ftex` files whose `.dds` is kept and models hidden far away do not count."
        },
        {
          "code": "migration_not_clean",
          "effect": "Nothing is written. Fix what the findings name in the old export and upgrade again. If a finding names something the old export does not hold, post the report on the /aesco/ server or the divegrass thread.",
          "severity": "Info",
          "when": "The upgrade of this export is not clean: a finding is an Error, or something was left out that shows in game."
        },
        {
          "code": "leftover_dropped",
          "effect": "It is not written, but the run stays clean.",
          "severity": "Warning",
          "when": "Content that never reached a player in game, wherever it sits (a refused portrait, a stray file, a second goalkeeper kit, a file directly in `Faces/`, `Boots/` or `Gloves/`, a model in a gloves folder whose `glove.xml` types it as neither a glove nor a hand, a referee's folder that the export's referee list leaves out, a team color past the fourth in the Team Note)."
        },
        {
          "code": "mtl_stray_text_dropped",
          "effect": "The text is dropped as the file is written back.",
          "severity": "Info",
          "when": "An old `.mtl` held text between its elements, which the compiler cannot read."
        },
        {
          "code": "roster_slot_empty",
          "effect": "It still becomes its player folder, with no `settings.toml`.",
          "severity": "Warning",
          "when": "A face folder's slot is empty in the save's roster."
        },
        {
          "code": "merge_kept_shared",
          "effect": "The boots or gloves folder is kept shared with a link instead.",
          "severity": "Info",
          "when": "A player folder and a boots or gloves folder that would merge into it each hold a file at the same path, with different bytes."
        },
        {
          "code": "wearer_assumed",
          "effect": "The pairing is reported so it can be checked. If it is wrong, rename the folder, or upgrade with the save the team was made in.",
          "severity": "Info",
          "when": "In an upgrade without the save, a boots or gloves folder was taken as belonging to the player at its ID's position in the team's old block of 25."
        },
        {
          "code": "wearer_by_name",
          "effect": "The folder goes to every player who wears the save's ID, as if that were its number. Check that it was meant for them.",
          "severity": "Warning",
          "when": "A boots or gloves folder carries an ID that no player of the team wears in the save, but its name part is the name of a rostered player, in the save or on his face folder, and in the save he wears a custom ID (above 100) that no folder of that kind carries."
        },
        {
          "code": "wearer_by_number",
          "effect": "The folder goes to every player who wears the save's ID, as if that were its number. Check that it was meant for them.",
          "severity": "Warning",
          "when": "A boots or gloves folder nobody wears has a same-numbered folder of the other kind, which was paired with a save ID by name or by order. A player also wears that ID for this kind, with no folder carrying it, so the folder takes it too."
        },
        {
          "code": "wearer_by_order",
          "effect": "The folder goes to every player who wears the save's ID, as if that were its number. Check that it was meant for them.",
          "severity": "Warning",
          "when": "The boots (or the gloves) had as many unworn folders as worn custom IDs no folder carried, so they were paired in order of ID and folder number."
        },
        {
          "code": "texture_duplicate_dropped",
          "effect": "The `.ftex` is dropped and the `.dds` kept, and the run stays clean. Check the kept one is the texture meant.",
          "severity": "Warning",
          "when": "A folder of the upgraded export held one texture stem twice, a `.dds` beside a `.ftex`, which the compiler would refuse."
        },
        {
          "code": "kit_without_config",
          "effect": "The kit still gets its folder, with its colors and any textures `Kit Textures/` has for it. In a `Full` export the compiler adds the template config, and a placeholder texture if the kit has no main one (`u0XXXp1.dds` for the first kit). In a `Midcup` export the installed kit keeps its config, and only its colors, its icon in the menus and those textures change.",
          "severity": "Warning",
          "when": "A Team Note kit entry gives a slot no `Kit Configs` config does."
        },
        {
          "code": "config_without_kit_entry",
          "effect": "Its `config.toml` is written all the same, so the kit is offered as the old export never offered it. Delete the kit's folder in the upgraded export if the kit should not be offered.",
          "severity": "Warning",
          "when": "A `Kit Configs` config gives a slot no Team Note kit entry does."
        },
        {
          "code": "kit_texture_copied",
          "effect": "That texture was copied into the kit.",
          "severity": "Info",
          "when": "A kit's config names another texture for a number or name."
        },
        {
          "code": "kit_texture_hoisted",
          "effect": "It was moved to `Kits/all/`, and the kits compile the same without the copies.",
          "severity": "Info",
          "when": "A texture every kit folder held with identical bytes."
        },
        {
          "code": "portrait_conflict",
          "effect": "The run is not clean, so nothing is written. Keep one portrait in the old export and upgrade again.",
          "severity": "Error",
          "when": "A `Portraits/` file and its slot's face-folder portrait differ in bytes, which the compiler would refuse."
        },
        {
          "code": "logo_small_carried",
          "effect": "It is kept as `logo_small.png`.",
          "severity": "Info",
          "when": "The old `_r` small logo is a different drawing."
        },
        {
          "code": "logo_small_dropped",
          "effect": "It is dropped, because the compiler regenerates it. Carry it by hand as `logo_small.png` if it was a variant.",
          "severity": "Info",
          "when": "The old `_r` small logo is a downscale of the large one."
        },
        {
          "code": "logo_fallback",
          "effect": "The largest usable image became `logo.png`, and no `logo_small.png` is written.",
          "severity": "Warning",
          "when": "The `Logo/` folder holds no usable `_r_ll` file."
        },
        {
          "code": "common_reference_kept",
          "effect": "It stays a path into the team's Common, in the new spelling `team_common_folder/`. If the folder of the `.mtl` or `.fmdl`, or one above it in the model's folder, holds a texture or link of that name, the model wears that one. Otherwise it wears the one in the export's `Common/`. If that has none either, only an installed CPK can still supply it or, in a referee export for PES 2015 to 2017, the compiler's own referee files.",
          "severity": "Warning",
          "when": "An `.mtl` or `.fmdl` reference into the team's `Common/` that names a file the input's `Common/` does not hold, or that a `.common` link cannot stand for (the model's folder already holds a texture or link of that name, or a `.mtl` or `.fmdl` in a subfolder names a Common subfolder)."
        },
        {
          "code": "model_far_dropped",
          "effect": "It is not written (the compiler would refuse it), but the run stays clean. Boots and gloves folders left with no model hide the boots or hands.",
          "severity": "Warning",
          "when": "A model whose every vertex sits more than 5000 units from the origin, which is how old exports hid a template's default face, hair or glove, by moving the whole model out of view."
        },
        {
          "code": "antiblur_dropped",
          "effect": "The model is written without them, and its meshes no longer ask for them, so nothing adds them back.",
          "severity": "Info",
          "when": "An `.fmdl` carrying anti-blur copies (duplicate meshes older models added to stay sharp under the game's blur)."
        },
        {
          "code": "custom_model_missing",
          "effect": "The run is not clean, so nothing is written. Add the folder to the old export, or take the ID off the player in the save.",
          "severity": "Error",
          "when": "In the save, a rostered player of a `Full` output wears a custom boots or gloves ID (above 100) that no migrated folder claims, and the output gives him no folder."
        },
        {
          "code": "custom_model_not_worn",
          "effect": "His `settings.toml` gets the hide ID of the kind (55 for boots, 11 for gloves), which the game also shows as no model.",
          "severity": "Info",
          "when": "In the save, a rostered player wears a custom boots or gloves ID that is the number of a folder of the other kind, the save's way of wearing no custom item of the kind."
        },
        {
          "code": "custom_model_unpaired",
          "effect": "The run is not clean, so nothing is written. Rename the folder meant for him to his ID, or take the ID off the player in the save.",
          "severity": "Error",
          "when": "In the save, a rostered player wears a custom boots or gloves ID (above 100) that no boots or gloves folder carries and no rule could pair, while an unworn folder of the kind is left."
        },
        {
          "code": "custom_model_hidden",
          "effect": "His `settings.toml` gets the hide ID of its kind (55 for boots, 11 for gloves), which the game shows as no model, the way a face folder carrying his whole body wants it. If a boots or gloves folder was meant, add it to the old export and upgrade again.",
          "severity": "Warning",
          "when": "In the save, a rostered player the output gives a folder wears a custom boots or gloves ID (above 100) that no migrated folder claims."
        },
        {
          "code": "base_copy_beside_face",
          "effect": "His own face is kept and the copy is not written. To give him the copied face instead, take the face's files out of his folder in the upgraded export and add there an empty file named after the copied player's ID plus `.copy` (`7511.copy`).",
          "severity": "Warning",
          "when": "In the save, a player who has a face of his own in the export also copies another player's face, and the game may have shown that one."
        },
        {
          "code": "base_copy_of_save_player",
          "effect": "The copy is written with that ID. If the cup you compile for numbers that team otherwise, rename the `.copy` file to the ID the copied player has in that cup.",
          "severity": "Info",
          "when": "In the save, a player copies the face of another cup player. The copied player's ID starts with his team's number in this save."
        },
        {
          "code": "settings_value_refused",
          "effect": "The key is left out of his file, so a compile gives him the game's default for it.",
          "severity": "Warning",
          "when": "In the save, a player's setting has a value that its key in `settings.toml` or `ingame_face.toml` cannot hold."
        },
        {
          "code": "settings_not_generated",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A player's `settings.toml` could not be generated at all."
        },
        {
          "code": "coverage_tag_chosen",
          "effect": "Check the tag is what the export should be. If it is not, pick the other Export type in the export's row (`--coverage` on the command line) and upgrade again. When the tag came from the name (`name`), change the name's second word instead.",
          "severity": "Info",
          "when": "The coverage tag the output's name took, and what decided it: `flag` for an Export type picked in place of the guess or for `--coverage`, `name` for a tag word the name already carried, `midcup` or `additions` for text the name holds, `default` when it holds neither."
        },
        {
          "code": "staging_folder_removed",
          "effect": "It was removed before this run wrote its output.",
          "severity": "Info",
          "when": "An earlier run's incomplete output folder, the output's name with `.upgrading` appended, was still there when this run started."
        },
        {
          "code": "nested_folders_fixed",
          "effect": "Found in the upgraded export. This does not stop the upgrade.",
          "severity": "Warning",
          "when": "The export's content sits one level too deep, inside a single folder."
        },
        {
          "code": "nested_root_ambiguous",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "Several folders inside the export each look like its root."
        },
        {
          "code": "nested_root_conflict",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A file at the export's root and one inside the nested folder resolve to the same place."
        },
        {
          "code": "players_txt_invalid",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "`players.txt` is not valid UTF-8, or it has no valid line in a referee export."
        },
        {
          "code": "refs_txt_ignored",
          "effect": "Found in the upgraded export. This does not stop the upgrade.",
          "severity": "Warning",
          "when": "A referee export holds both `players.txt` and the old `refs.txt` name."
        },
        {
          "code": "source_read_failed",
          "effect": "It is not migrated, and the run is not clean, so nothing is written. An unreadable Team Note (it decides the team) or a referee export's `refs.txt` or `refs list.txt` (it decides the roster) stops the run at once.",
          "severity": "Error",
          "when": "A file of the input could not be read after its listing did."
        },
        {
          "code": "export_empty",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "No usable content was found at the export's root."
        },
        {
          "code": "team_name_unknown",
          "effect": "Nothing is written. Fix the `Team:` line or rename the export so its first word is the team's name.",
          "severity": "Error",
          "when": "The Team Note's `Team:` line, or the export's name when there is no such line, is no team name: it is empty, or holds a space or an inner `/`."
        },
        {
          "code": "export_tag_missing",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A team export's name has neither `Full` nor `Midcup` as its second word."
        },
        {
          "code": "export_layout_old",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "The export is in the old layout, which the compiler does not read: it has a root folder named `Kit Configs`, `Kit Textures` or `Other` (kits live in `Kits/`), or it is a referee export with a `Refs list.txt` and no folder in `Players/`."
        },
        {
          "code": "players_txt_missing",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A referee export has no `players.txt` (nor the old `refs.txt` name)."
        },
        {
          "code": "players_txt_line_invalid",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A nonblank line of `players.txt` does not give a slot number and a folder name."
        },
        {
          "code": "players_txt_slot_invalid",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A `players.txt` line's slot is outside 01-23 (teams) or 01-35 (refs)."
        },
        {
          "code": "players_txt_slot_duplicate",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "`players.txt` assigns the same slot more than once, so the roster is ambiguous."
        },
        {
          "code": "players_txt_target_missing",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A `players.txt` line names a folder that does not exist. `closest`, if given, is probably the name meant."
        },
        {
          "code": "player_unlisted",
          "effect": "Found in the upgraded export. The compiler would leave it out, so the run is not clean and nothing is written.",
          "severity": "Warning",
          "when": "`players.txt` is present but does not list this player folder, whatever number its name carries."
        },
        {
          "code": "player_folder_number_invalid",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "Without `players.txt`, a player folder's name is not a number from 1 to 23, alone or followed by a space or a `-` and the player's name (`05`, `05 Bob`, `05 - Bob`)."
        },
        {
          "code": "player_number_duplicate",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "Without `players.txt`, two player folder names claim the same slot."
        },
        {
          "code": "file_type_disallowed",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A file sits where its kind is not allowed, anywhere in a player or shared folder, in a kit folder, or in `Collars/`: its extension is disallowed, it is a `.copy` link in a referee export, or, below a subfolder, it is a marker, a `settings.toml`, an `ingame_face.toml`, a `.copy` link or a per-player file."
        },
        {
          "code": "common_file_disallowed",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A file sits in `Common/` that is not model content (a model, `.mtl`, `materials.toml`, `.skl`, `.fclo`, `.xml`, `.bin`, texture or `.txt` note would be)."
        },
        {
          "code": "player_layout_proto",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A referee export's player folder has a `face/`, `boots/`, `gloves/` or `common/` subfolder directly inside, the layout of older referee exports (in a team export those are ordinary subfolders)."
        },
        {
          "code": "shared_link_duplicate",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A player folder has more than one shared link for a part (face, boots or gloves), counted over the whole folder, subfolders included. Two links naming one folder count once."
        },
        {
          "code": "copy_link_duplicate",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A player folder has `.copy` links to more than one player. Two spellings of one ID count once."
        },
        {
          "code": "copy_link_with_face",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A player folder has a `.copy` link beside a face of the player's own, which the game would not show: an explicit face model (`face_high`, `hair_high` or `oral`, in any format), a `.common` link to one, a `Faces/` link or an `ingame_face.toml`."
        },
        {
          "code": "copy_link_id_invalid",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A `.copy` link's name is not a player's ID (a number other than 0), or is the ID of the player whose folder it is in."
        },
        {
          "code": "link_target_missing",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A link file names a shared folder that does not exist. `closest`, if given, is probably the name meant."
        },
        {
          "code": "common_link_missing",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A `.common` link names a file missing from `Common/` (a `kitN` name or folder stands for its set). `closest`, if given, is probably the name meant."
        },
        {
          "code": "link_target_dropped",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A shared-folder or `.common` link names a target that was left out for its own finding."
        },
        {
          "code": "shared_folder_orphaned",
          "effect": "Found in the upgraded export. The compiler would leave it out, so the run is not clean and nothing is written.",
          "severity": "Warning",
          "when": "A shared `Faces/`, `Boots/` or `Gloves/` folder is linked by no player."
        },
        {
          "code": "fpc_conflict",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A player folder holds both `fpc_on` and `fpc_off`."
        },
        {
          "code": "ingame_face_marker_renamed",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A player folder holds `ingame_face` or `ingame_face.txt`, the in-game face marker's old name. The marker is now `ingame_face.toml`, which also holds the in-game face's keys."
        },
        {
          "code": "ingame_face_explicit_face_model",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A player folder holds `ingame_face.toml` beside an explicit face model (`face_high`, `hair_high` or `oral`, in any format), a `.common` link to one, or a `Faces/` link, and any of them needs the face folder the marker suppresses."
        },
        {
          "code": "texture_stem_conflict",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "Two images in one folder share a name, whatever their extensions (`hair.dds` beside `hair.png`, or beside the link `hair.png.common`), or two in `Portraits/` share a number."
        },
        {
          "code": "fmdl_name_invalid",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "In PES 2018 to 2021, a model anywhere in a shared `Boots/` or `Gloves/` folder, or one a `.common` link there stands for, has a name that does not resolve to that category's allowed names."
        },
        {
          "code": "model_name_invalid",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "In PES 2015 to 2017, a model anywhere in a shared `Boots/` or `Gloves/` folder lacks that category's suffix."
        },
        {
          "code": "edithair_unsupported",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "In PES 2015 to 2017, a `face_edithair.xml` or `hair.xml` sits anywhere in a player or shared folder."
        },
        {
          "code": "kits_folder_missing",
          "effect": "Found in the upgraded export. This does not stop the upgrade. The compiler would replace the team's kits with placeholders.",
          "severity": "Warning",
          "when": "A team's `Full` export has no kits."
        },
        {
          "code": "kit_folder_invalid",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A `Kits/` subfolder's name is not a slot (`p1`-`p9`, `g1` or `all`), alone or followed by a space or a `-` and a label (`p1`, `p1 Lakers`, `p1 - Lakers`). `closest`, if given, is probably the name meant."
        },
        {
          "code": "kit_slot_duplicate",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "Two `Kits/` subfolders resolve to the same slot (`p1/` and `p1 - Lakers/`)."
        },
        {
          "code": "kit_texture_name_invalid",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A kit texture's name does not carry the `kit` prefix (`kit.dds`, `kit_mask.dds`)."
        },
        {
          "code": "kit_layout_conflict",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A kit folder holds both `pre-fox` and `fox` markers."
        },
        {
          "code": "kit_icon_invalid",
          "effect": "Found in the upgraded export. The compiler would leave it out, so the run is not clean and nothing is written.",
          "severity": "Warning",
          "when": "A kit's `icon_<N>` marker is numbered above 23, or the kit holds two or more (each is reported)."
        },
        {
          "code": "kit_all_file_ignored",
          "effect": "Found in the upgraded export. The compiler would leave it out, so the run is not clean and nothing is written.",
          "severity": "Warning",
          "when": "`Kits/all/` holds something other than kit textures (`config.toml`, `colors.txt`, an `icon_<N>` marker, anything else)."
        },
        {
          "code": "kit_all_unused",
          "effect": "Found in the upgraded export. This does not stop the upgrade.",
          "severity": "Warning",
          "when": "`Kits/all/` is present, but there is no kit folder to inherit from it."
        },
        {
          "code": "kit_textures_inherited",
          "effect": "Found in the upgraded export. This does not stop the upgrade.",
          "severity": "Info",
          "when": "A kit lacks texture names that `Kits/all/` provides."
        },
        {
          "code": "portrait_name_invalid",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A `Portraits/` file is not a texture named by a number from 1 to 23, alone or followed by a space or a `-` and any text (`05.dds`, `05 Bob.png`, `05 - Bob.png`)."
        },
        {
          "code": "portrait_missing",
          "effect": "Found in the upgraded export. This does not stop the upgrade.",
          "severity": "Warning",
          "when": "In PES 2017 to 2021, a player of an export upgraded as `Full` has no portrait."
        },
        {
          "code": "logo_missing",
          "effect": "The run is not clean, so nothing is written. Put the logo in the old export's `Logo/` folder as `emblem_0XXX_r_ll.png`. If the export only adds to what is installed, it needs no logo: upgrade it as Midcup (`--coverage midcup`), or, when its name already says `Full`, change that word to `Midcup`.",
          "severity": "Error",
          "when": "An export upgraded as `Full` has no logo: the old export has no `Logo/` folder, or nothing in it can be taken as the logo."
        },
        {
          "code": "logo_file_invalid",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A root `logo*` file has an unknown tag in its name, is in a format the compiler does not read, or does not decode."
        },
        {
          "code": "logo_role_duplicate",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "Two files claim the same logo role (two `logo*`, or two `logo_small*`)."
        },
        {
          "code": "logo_small_without_main",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "A `logo_small*` image is present with no main `logo*`."
        },
        {
          "code": "root_file_unexpected",
          "effect": "Found in the upgraded export. The compiler would leave it out, so the run is not clean and nothing is written.",
          "severity": "Warning",
          "when": "An unknown file or folder sits at the export's root (a stale `wrapper/` beside a usable root included), or a file sits directly inside `Players/`, `Kits/`, `Faces/`, `Boots/` or `Gloves/`, all of which hold only folders."
        },
        {
          "code": "notes_found",
          "effect": "Found in the upgraded export. This does not stop the upgrade.",
          "severity": "Info",
          "when": "The export's root holds a non-empty `notes.txt`."
        },
        {
          "code": "notes_encoding_invalid",
          "effect": "The run is not clean, so nothing is written.",
          "severity": "Error",
          "when": "The root `notes.txt` is not valid UTF-8."
        }
      ],
      "title": "Export upgrader",
      "topics": [
        {
          "body": "The Export upgrader migrates exports in the old (AET) layout to the new\nformat the Compiler reads. Its command runs from a terminal opened in the\nfolder that holds `UTW.exe`.\n\n```text\n.\\UTW export-upgrader upgrade [<export>...] [--all <DIR>] [--savefile <EDIT> | --loose]\n    [--coverage full|midcup] [-o <dir>]\n```\n\n`upgrade` takes one or more old exports, each a folder, a `.zip` or a `.7z`.\n`--all <DIR>` adds every export in the folder DIR. The original exports are never\nmodified, and each upgrade writes a complete new export or nothing.\n\n**Who wears which boots and gloves**\n\nTeam exports take `--savefile`, naming the save (`EDIT00000000`, `EDIT.bin`\non PES 2015) that says which player wears which boots and gloves, or `--loose`\nto guess the wearer of each boots or gloves folder from its ID alone. Referee exports (their name's\nfirst word is `refs`) take neither.\n\nWith `--loose` each boots or gloves folder goes to the player at its ID's\nposition in the team's old block of 25 IDs (`k0128` is player 03 of the 126\nblock). Each pairing is reported as `wearer_assumed`, so it can be checked.\nWithout a save no look is written.\n\n**Full or Midcup**\n\nThe output is a new folder beside the input, or inside the folder `-o` names. Its\nname is the team's name without its slashes (`co` for `/co/`), then the coverage tag,\nthen the rest of the old name: `co - Spring` becomes `co Full - Spring`. Names that\nalready have a tag there keep it, and any others that hold `midcup` or `additions` get\n`Midcup` instead of `Full`. Where the new name would be the input's own, it ends in\n` upgraded` (`co Full Spring upgraded`).\n`--coverage full` or `--coverage midcup` sets the tag, unless the name already has\nthe other one after the team's name.\n\nCheck the tag (`coverage_tag_chosen` reports it): exports that were only a mid-cup\nupdate get `Full` when their name says neither, and `Full` exports without kits\ncompile placeholder ones in place of the team's installed kits.\n\n**Exit codes**\n\n- 0 when the migration is clean;\n- 1 when the migration is not clean;\n- 2 when the command, or one of its exports, was refused: nothing is written for it (a bad argument, an export that does not\n  exist, a savefile that does not read as a save or does not hold the team);\n- 3 when the output folder already exists, or the output could not be written.\n\nWith several exports, the exit code is the highest any of them gave.\n",
          "slug": "command-line",
          "title": "Running from a terminal"
        },
        {
          "body": "The window upgrades every export in the `old_exports` folder beside the app, and leaves the old ones\nas they are. The upgraded ones go into the `exports` folder, where the Compiler reads them.\n\n**The save**\n\nOld exports do not say which player wears which boots and gloves, nor how the players look: their\nskin, build, strip style and in-game faces. All of that is in the save the team was made in, so pick\nthat one in **Save**. The window fills in your newest save of the PES version picked, which may be\nanother one. Referee exports need no save.\n\nIf you don't have it, tick **Upgrade without the save**. Each boots or gloves folder then goes to\nthe player its number stands for, so check who wears what. The players' looks are lost, and\ncompiling gives them the game's default look.\n\nWhen a row says \"The save holds no team named\" and the team's name, click its **Browse…** and pick the\nsave the team was made in. If **Save** already names that one, put the team in it, in PES or with the\nSave editor. Once the save is written, the window reads the exports again by itself.\n\n**Full or Midcup**\n\n`Full` exports replace the team's kits in the game, and `Midcup` ones add to what is there. The\nwindow takes `Full` when an export's name does not tell, so check each one: `Full` exports with no\nkits put placeholder kits in place of the team's installed ones.\n\nWhen the name already has the word after the team, the choice is greyed out. Rename the old export to\nchange it.\n\n**Cancel**\n\nWhile an upgrade runs, the Upgrade button reads **Cancel**. The exports already upgraded stay in `exports`, and the one being\nwritten is either finished or taken out, never left half done. Click **Upgrade** again to upgrade the rest.\n\n**When an export has an error**\n\nIt is not upgraded, but the others are. Fix what its message says. When you change the old export, the\nwindow reads it again by itself. For an `unmigrated_content` message, **Fixing unmigrated content**\nsays what to do for each reason.\n\n**When an export \"already exists\"**\n\n`exports` already holds a folder with the name of the upgraded export. The old export is not\nupgraded, because that would undo what you changed in that folder.\n\n- To take it off the list, move the old export out of `old_exports`.\n- To upgrade it anyway, first delete that folder, or move it out of `exports`.\n\n**When an export is \"Skipped\"**\n\nAnother old export upgrades to the same folder, so only the first of the two is upgraded. This happens when an archive is left\nbeside the folder you extracted from it, and then there is nothing more to do. If they are different exports and you want this\none instead, move the other out of `old_exports`.\n",
          "slug": "window",
          "title": "The window"
        },
        {
          "body": "An `unmigrated_content` line names content the old export was meant to show in\ngame, which the migration could not place. While any such line stands, the run\nwrites nothing: fix the cause in the old export and upgrade again.\n\nThe path after `at` is the file or folder the line is about, then `reason=`\nnames the cause, one of the values below. Where two files or folders claim one\nplace, `other=` names the one that has it. Some causes add `line=` for the\nTeam Note entry or `error=` for why a file does not read.\n\n**Face folders and portraits**\n\n- `slot_invalid`: the face folder's number, the two digits after its name's\n  first three characters (`15` in `XXX15 - Snuffy`), is not a player number\n  from 01 to 23 (`XXX24`, `ab15x`). Rename the folder so it is.\n- `slot_taken`: a second face folder claims a player's number; `other=` names\n  the folder that has it. Merge their files into one, or rename the one meant\n  for a different player.\n- `portrait_taken`: two portraits claim one player, a second `Portraits/` file\n  of one number or two files ending `portrait.dds` inside one face folder.\n  Keep one of them.\n\n**Boots and gloves folders**\n\n- `id_invalid`: the folder's name is not a boots folder's `k` or a gloves\n  folder's `g` and four digits, the name part after them optional\n  (`k0430`, `k0430 - Crocs`), nor a gloves folder's `g` and exactly three\n  digits alone (`g567`; `g567 - Mitts` is not one). Rename it to one of\n  those forms, the letter lowercase.\n- `id_taken`: a second boots or gloves folder carries one ID; `other=` names\n  the folder that has it. Keep one of the two, or renumber it.\n- `loose_unplaceable`: in an upgrade without the save, the folder's ID sits on a\n  spare position of its kind's block of 25 IDs, or past the block, so it is no\n  player's. Rename it to an ID of the block, or upgrade with the save, which says\n  who wears it: untick **Upgrade without the save** and pick the save in **Save**\n  (on the command line, `--savefile` in place of `--loose`).\n\n**Kit configs, kit textures and the Team Note**\n\n- `config_name_invalid`: the file's name is no config name\n  (`XXX_DEF_1st_realUni.bin`, `_GK1st_` for the goalkeeper's). Rename it to\n  that form, or remove it if it is no kit config.\n- `config_too_deep`: the file sits deeper than the one `Kit Configs` subfolder\n  the old layout read. Move it up into `Kit Configs/` or its subfolder.\n- `config_taken`: a second config of one kit, different in content; `other=`\n  names the one kept. Keep one of the two.\n- `config_undecodable`: the file does not read as a kit config (`error=` says\n  why). Replace it or remove it. Kits left with no config still get their folder\n  if the Team Note lists them or, in a `Midcup` export, if `Kit Textures/` has a\n  texture for them. Otherwise the upgraded export leaves those kits out.\n- `kit_entry_past_ninth`: a player kit entry of the Team Note past the ninth\n  (`line=` the entry): there is no kit number for it. Remove it, or mark it\n  `gk:` when it was meant as the goalkeeper's.\n- `colors_unreadable`: a Team Note entry's colors do not read, a team-color\n  entry's or a kit entry's (`line=` the entry). Fix the line: a color is\n  `#RRGGBB` or three numbers (`211 74 79`), and a kit entry's two colors split\n  at ` - `.\n- `texture_undecodable`: an image file does not read, a kit `.ftex` that\n  fails its conversion or a PNG in `Logo/` (`error=` says why). Save it again\n  in a readable form, or replace it.\n- `texture_name_taken`: two kit textures would land on the same name in the\n  upgraded kit (`u0XXXp1.dds` beside `u0XXXp1.ftex`); `other=` names the one\n  kept. Keep one of the two.\n\n**The `Logo` folder**\n\n- `logo_member_invalid`: the file is not a logo image the old format reads:\n  it sits in a subfolder, or its name ends in none of `_r_ll.png`, `_r_l.png`,\n  `_r.png`. Rename it to the ending it was meant as, or move it out of\n  `Logo/`.\n- `logo_role_taken`: a second file claims one of the three endings, two\n  ending `_r.png` for example; `other=` names the one kept. Keep one file per\n  ending.\n\n**Models and other files**\n\n- `mtl_unparsable`: the `.mtl` cannot be read even after stray text inside it\n  is dropped (`error=` says why). Fix the file in a text editor, or remove it\n  from the folder.\n- `path_taken`: two files would land on the same path in the upgraded export\n  once renames apply (`A.dds` beside `a.dds`, or numbered copies of one kit\n  texture, `u0731p2.dds` beside `u0799p2.dds`); `other=` names the one kept.\n  Keep one of the two.\n  A copy spelled with letters (`u0XXXp2.dds`) beside numbered ones is no\n  conflict: it is the one the game loaded, so it is kept and each numbered\n  copy is dropped as a leftover.\n- `note_taken`: a second `.txt` at the export's root whose name holds `note`;\n  `other=` names the file read as the Team Note. Keep one of the two.\n- `unclaimed`: the file sits where nothing reads it: directly in `Players/` or\n  inside a folder the export does not use (a `Players/` folder in a team\n  export, `Kit Configs/` in a referee export). Move it into a folder the\n  export reads, or remove it.\n\n**Referee exports**\n\n- `model_unreferenced`: a model in the referee's `common/` that no `face.xml`\n  in his folder names. Remove it, or name it in a `face.xml`.\n- `name_taken`: the files in the referee's `face/`, `boots/`, `gloves/` and\n  `common/` subfolders move up into his folder, and two files with different\n  content would land on the same path there (`other=` the other file). Both come\n  from those subfolders, or one was already in his folder. Keep one of the two.\n- `stem_taken`: two textures whose names differ only in the extension, a\n  `hair.dds` and a `hair.ftex`, would land side by side in the referee's folder\n  (`other=` the other file). Both come from his `face/`, `boots/`, `gloves/` and\n  `common/` subfolders, or one was already in his folder. Keep one of the two.\n- `nested_layout`: one of the referee's `face/`, `boots/`, `gloves/` or\n  `common/` subfolders holds another folder of the same four names inside it\n  (`face/face/`). Move the inner folder's files up into the outer one.\n- `roster_not_utf8`: the export's `refs.txt` or `refs list.txt` is not\n  UTF-8, so no `players.txt` can be written. Save it with UTF-8 encoding.\n",
          "slug": "unmigrated-content",
          "title": "Fixing unmigrated content"
        }
      ]
    }
  ]
};
