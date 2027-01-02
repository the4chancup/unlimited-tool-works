//! The Export upgrader's message catalog (`spec/export_upgrader.md` "Message
//! catalog"): each code the command reports, its severity, and the `Message` it
//! is sent as. The report names two exports: the input (export 1) for what is
//! found in it, the output (export 2) for the shared validation's findings on
//! what was written. Each row also carries the member-facing `when`/`effect`
//! the help's generated Messages topic shows; the console prints the code with
//! its context fields.

use std::borrow::Cow;

use aesthetics_export::{IssueScope, ValidationIssue};
use studio_core::{CatalogRow, Disposition, ExportId, Message, MessageCode, Scope, Severity};

use crate::source::SourceFailure;

/// The tool's id: its CLI subcommand and the owner of its message codes.
pub(crate) const TOOL_ID: &str = "export-upgrader";

/// The input export's id in this run's events.
pub(crate) const INPUT: ExportId = ExportId(1);
/// The output export's.
pub(crate) const OUTPUT: ExportId = ExportId(2);

/// The codes the tool reports itself. `team_name_unknown` and
/// `source_read_failed` are shared with the structure pass's `ISSUE_CODES`:
/// the catalog reuses the compiler's codes for them. So they live in
/// `CATALOG`'s issue rows and are emitted by string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Code {
    /// The input holds nothing an old export holds; nothing is written.
    NoOldExport,
    /// The input is already in the UTW format; nothing is written.
    AlreadyUpgraded,
    /// A `refs` export without a `refs.txt` or `refs list.txt` holds no
    /// roster to migrate: nothing is written (step 9).
    RefsTxtMissing,
    /// The archive does not open or its listing is refused (the compiler's
    /// code); nothing is written (`path`, `error`).
    ExportExtractFailed,
    /// A later team of the save folds to the export's team name: the first
    /// in record order is the export's, the later left out (`team` the
    /// later team's ID, `kept` the first's).
    SaveTeamNameRepeated,
    /// An entry inside the old format's folders that no step migrates
    /// (step 10), entry by entry; a leftover outside them is
    /// `leftover_dropped`. Its context opens with `reason`, the cause
    /// from `UnmigratedReason`'s closed set, then `other`, the other
    /// candidate's input path, where two candidates claim one place.
    UnmigratedContent,
    /// The last line: no Error finding, and nothing dropped that a clean upgrade keeps.
    MigrationClean,
    /// The last line otherwise; nothing is written ("Verification").
    MigrationNotClean,
    /// Content that never reached a player in game (step 10): outside the
    /// old format's layout — a top-level folder the AET does not define, a
    /// root file other than the format's own, a file under `Other/` — or
    /// inside it — a stray file, an item folder no save record names, a
    /// file directly in `Faces/`, `Boots/` or `Gloves/`, a referee folder
    /// the list does not name — or a Note's team color past the fourth.
    /// Dropped, and the run stays clean since the Studio export needs none
    /// of it.
    LeftoverDropped,
    /// An old `.mtl` held text between its elements: dropped as the file is
    /// written back, since the compiler's reader refuses it (step 7).
    MtlStrayTextDropped,
    /// A face folder whose slot the save's roster leaves empty: it still
    /// becomes its player folder, with no `settings.toml` (`slot`).
    RosterSlotEmpty,
    /// A path a player folder and a merging item folder share with different
    /// bytes: the item folder is kept shared with a link instead (`path`, the
    /// first clashing path relative to the player folder).
    MergeKeptShared,
    /// Loose mode's assumed wearer of an item folder (step 11): the ID's
    /// position in its kind's old block of 25, reported so the pairing can be
    /// checked (`id`, the folder's four-digit ID; `slot`, the player's).
    WearerAssumed,
    /// An item folder no save record wears, paired with a rostered player by
    /// its name part being one of his names (his face folder's, its name
    /// part or his save name): his worn custom ID of the kind carried no
    /// folder (`slot`, `id` the save's ID). Reported so the pairing can be
    /// checked.
    WearerByName,
    /// An unworn item folder that followed its same-numbered folder of the
    /// other kind, taking the worn ID that folder paired with — a missing
    /// ID of its own kind (`slot`, `id` the save's ID, `from` the other
    /// kind's folder). Reported so the pairing can be checked.
    WearerByNumber,
    /// An unworn item folder paired in sorted order when its kind held as
    /// many missing custom IDs as unworn folders (`slot`, `id` the save's
    /// ID). Reported so the pairing can be checked.
    WearerByOrder,
    /// A folder of the output holding one texture stem as both a `.dds` and
    /// a `.ftex`, which the shared validation refuses: the `.ftex` is
    /// dropped and the `.dds` kept (`kept`, the `.dds`'s output path). A
    /// pair no model uses drops both as leftovers instead.
    TextureDuplicateDropped,
    /// A kit slot a Note kit entry gives and no `Kit Configs` config does:
    /// the kit folder is still written, with the colors and the slot's
    /// `Kit Textures` files. Its config is the compiler's template or, for a
    /// `Midcup` export, the installed kit's (`slot`).
    KitWithoutConfig,
    /// A kit slot a `Kit Configs` config gives and no Note kit entry does:
    /// its `config.toml` is written all the same, the kit offered as the old
    /// export never offered it (`slot`).
    ConfigWithoutKitEntry,
    /// A kit's config field named another texture: the named texture was
    /// copied into the kit under the field's generic name (`kit`, `stem` the
    /// field's, `from` the source's slot and stem).
    KitTextureCopied,
    /// A texture every kit folder held byte-identically: it moved to
    /// `Kits/all/` (`stem`, the first kit's spelling).
    KitTextureHoisted,
    /// A `Portraits/` file and its slot's face-folder portrait differ in
    /// bytes: the compiler's deep pass would refuse the export (`slot`).
    PortraitConflict,
    /// The old `_r` small logo is a different drawing, kept as
    /// `logo_small.png` (`share`, the differing pixels' percentage).
    LogoSmallCarried,
    /// The old `_r` small logo is a downscale of the large one, dropped:
    /// the compiler regenerates it (`share`).
    LogoSmallDropped,
    /// No usable `_r_ll` member: the largest usable one became `logo.png`.
    LogoFallback,
    /// An `.mtl`/`.fmdl` reference into the team's `Common/` kept as a game
    /// path, its `common/???/` written `team_common_folder/`: the file is not in the
    /// input's `Common/`, a link would clash with a texture or a link of that
    /// stem in the model's folder, or an `.mtl`/`.fmdl` in a subfolder names a
    /// Common subfolder (`reference`, the path as written). The compiler looks
    /// a game path's file name up nearest first from the file's own folder to
    /// the model's, before `Common/`, so a texture there is the one worn.
    CommonReferenceKept,
    /// A model every vertex of which sits more than 5000 units from the
    /// origin — the old exports' way of hiding a template's default face,
    /// hair or one glove — dropped since the compiler refuses that
    /// geometry (`vertices`, the model's vertex count). The run stays
    /// clean.
    ModelFarDropped,
    /// An `.fmdl` carrying anti-blur copies (meshes flagged
    /// `Is-Antiblur-Meshes`), written without them and with every mesh's
    /// request for one (`Has-Antiblur-Meshes`) cleared, so no later pass
    /// adds them back (`meshes`, the count dropped).
    AntiblurDropped,
    /// A rostered player of a Full output that the output gives no folder
    /// wears a custom boots or gloves ID (above 100) no migrated folder
    /// claims: the content is missing (step 8; `slot`, `name`, `key` the
    /// ID's own, `id`). A player the output gives a folder is
    /// `CustomModelHidden` instead; a Midcup output leaves a folderless
    /// player as installed and reports neither.
    CustomModelMissing,
    /// A rostered player whose worn custom boots or gloves ID is the number
    /// of a folder of the other kind: the save's way of wearing no custom
    /// item of the kind. His `settings.toml` gets the hide ID of the kind
    /// (`slot`, `name`, `key`, `id`, `written`), where
    /// `CustomModelHidden` reports the same write for a folder the member
    /// may have forgotten.
    CustomModelNotWorn,
    /// A rostered player's worn custom ID (above 100) no rule could pair a
    /// folder to, left beside an unworn folder of its kind: the save and
    /// the export disagree and nothing says which folder is his (`slot`,
    /// `key` the ID's own, `id`). One left with no unworn folder is
    /// reported as any unclaimed ID is: `CustomModelHidden` for a player the
    /// output gives a folder, `CustomModelMissing` for one a Full output
    /// gives none.
    CustomModelUnpaired,
    /// A rostered player the output gives a folder wears a custom boots or
    /// gloves ID (above 100) no migrated folder claims: his
    /// `settings.toml` gets the hide ID of its kind, which the game shows
    /// as no model, the way a face folder carrying his whole body wants it
    /// (step 8; `slot`, `name`, `key` the ID's own, `id` the worn ID,
    /// `written` the hide ID written). The run stays clean.
    CustomModelHidden,
    /// A player whose record copies another player's face has a face of his
    /// own in his face folder: the face stays and no link is written, though
    /// the game showed the copy (`id`, the copied player's).
    BaseCopyBesideFace,
    /// A `.copy` link names a player of one of the save's own teams, whose ID
    /// another save may give to someone else (`slot` and `name`, the player
    /// who copies; `id`, `copied` and `team`, the copied player's ID, name and
    /// team).
    BaseCopyOfSavePlayer,
    /// A value of the save that its key in the player's `settings.toml` or
    /// `ingame_face.toml` cannot hold: the key is left out of the file, and a
    /// compile then writes the key's default (`slot`, `name`, `key` the dotted
    /// key, `value` as `pes_savefile`'s `RefusedValue::value` gives it).
    SettingsValueRefused,
    /// A player's `settings.toml` could not be generated at all (`slot`,
    /// `name`, `error` the failure's text).
    SettingsNotGenerated,
    /// A team export's coverage tag, reported on every `upgrade` so the
    /// guess is never silent (`tag`, `source`;
    /// `spec/export_upgrader.md` "Message catalog").
    CoverageTagChosen,
    /// An earlier run's staging folder for this output, removed before the
    /// write (`path`; `spec/export_upgrader.md` "Message catalog").
    StagingFolderRemoved,
}

impl Code {
    /// The code as the console prints it and the help window lists it.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Code::NoOldExport => "no_old_export",
            Code::AlreadyUpgraded => "already_upgraded",
            Code::RefsTxtMissing => "refs_txt_missing",
            Code::ExportExtractFailed => "export_extract_failed",
            Code::SaveTeamNameRepeated => "save_team_name_repeated",
            Code::UnmigratedContent => "unmigrated_content",
            Code::MigrationClean => "migration_clean",
            Code::MigrationNotClean => "migration_not_clean",
            Code::LeftoverDropped => "leftover_dropped",
            Code::MtlStrayTextDropped => "mtl_stray_text_dropped",
            Code::RosterSlotEmpty => "roster_slot_empty",
            Code::MergeKeptShared => "merge_kept_shared",
            Code::WearerAssumed => "wearer_assumed",
            Code::WearerByName => "wearer_by_name",
            Code::WearerByNumber => "wearer_by_number",
            Code::WearerByOrder => "wearer_by_order",
            Code::TextureDuplicateDropped => "texture_duplicate_dropped",
            Code::KitWithoutConfig => "kit_without_config",
            Code::ConfigWithoutKitEntry => "config_without_kit_entry",
            Code::KitTextureCopied => "kit_texture_copied",
            Code::KitTextureHoisted => "kit_texture_hoisted",
            Code::PortraitConflict => "portrait_conflict",
            Code::LogoSmallCarried => "logo_small_carried",
            Code::LogoSmallDropped => "logo_small_dropped",
            Code::LogoFallback => "logo_fallback",
            Code::CommonReferenceKept => "common_reference_kept",
            Code::ModelFarDropped => "model_far_dropped",
            Code::AntiblurDropped => "antiblur_dropped",
            Code::CustomModelMissing => "custom_model_missing",
            Code::CustomModelNotWorn => "custom_model_not_worn",
            Code::CustomModelUnpaired => "custom_model_unpaired",
            Code::CustomModelHidden => "custom_model_hidden",
            Code::BaseCopyBesideFace => "base_copy_beside_face",
            Code::BaseCopyOfSavePlayer => "base_copy_of_save_player",
            Code::SettingsValueRefused => "settings_value_refused",
            Code::SettingsNotGenerated => "settings_not_generated",
            Code::CoverageTagChosen => "coverage_tag_chosen",
            Code::StagingFolderRemoved => "staging_folder_removed",
        }
    }

    /// Every own code, for the catalog test.
    #[cfg(test)]
    const ALL: &'static [Code] = &[
        Code::NoOldExport,
        Code::AlreadyUpgraded,
        Code::RefsTxtMissing,
        Code::ExportExtractFailed,
        Code::SaveTeamNameRepeated,
        Code::UnmigratedContent,
        Code::MigrationClean,
        Code::MigrationNotClean,
        Code::LeftoverDropped,
        Code::MtlStrayTextDropped,
        Code::RosterSlotEmpty,
        Code::MergeKeptShared,
        Code::WearerAssumed,
        Code::WearerByName,
        Code::WearerByNumber,
        Code::WearerByOrder,
        Code::TextureDuplicateDropped,
        Code::KitWithoutConfig,
        Code::ConfigWithoutKitEntry,
        Code::KitTextureCopied,
        Code::KitTextureHoisted,
        Code::PortraitConflict,
        Code::LogoSmallCarried,
        Code::LogoSmallDropped,
        Code::LogoFallback,
        Code::CommonReferenceKept,
        Code::ModelFarDropped,
        Code::AntiblurDropped,
        Code::CustomModelMissing,
        Code::CustomModelNotWorn,
        Code::CustomModelUnpaired,
        Code::CustomModelHidden,
        Code::BaseCopyBesideFace,
        Code::BaseCopyOfSavePlayer,
        Code::SettingsValueRefused,
        Code::SettingsNotGenerated,
        Code::CoverageTagChosen,
        Code::StagingFolderRemoved,
    ];
}

/// The cause an `unmigrated_content` finding names in its `reason`
/// context (`spec/export_upgrader.md` "What it does", step 10): one
/// variant per cause — two sites reporting the same cause
/// share the variant. Where two candidates claim one place the finding
/// also carries `other`, the other candidate's input path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnmigratedReason {
    /// A face folder's name gives no slot 01-23 (`XXX24`, `ab15x`): the
    /// whole folder is refused.
    SlotInvalid,
    /// A second face folder claims a slot already taken (`other` the
    /// first folder's input path).
    SlotTaken,
    /// Two portraits claim one player: a second `Portraits/` file of one
    /// slot, or a second `*portrait.dds` inside one face folder (`other`
    /// the other candidate's input path).
    PortraitTaken,
    /// An item folder's name is no `k` + four digits, nor `g` + four
    /// digits or `g` and exactly three digits alone (`K0430`, `k430`,
    /// `g567 - Mitts`): the whole folder is refused.
    IdInvalid,
    /// A second boots or gloves folder carries one ID (`other` the first
    /// folder's input path).
    IdTaken,
    /// Loose mode cannot place the folder's ID: it sits on a spare
    /// position of its kind's inferred block, or past it (step 11).
    LooseUnplaceable,
    /// A `Kit Configs` file's name is no config name
    /// (`???_DEF_<ordinal>_realUni.bin`).
    ConfigNameInvalid,
    /// A `Kit Configs` file sits deeper than the one subfolder the old
    /// layout flattened.
    ConfigTooDeep,
    /// A second config of one kit slot, its bytes different (`other` the
    /// kept config's input path).
    ConfigTaken,
    /// A kit config does not decode (`error` the failure).
    ConfigUndecodable,
    /// A Note player kit entry past the ninth has no Studio kit slot
    /// (`line` the entry).
    KitEntryPastNinth,
    /// A Note color entry's colors do not read, a team-color entry's or
    /// a kit entry's (`line` the entry).
    ColorsUnreadable,
    /// An image file does not decode: a kit `.ftex` that fails its
    /// conversion or a `Logo/` member's PNG (`error` the failure).
    TextureUndecodable,
    /// A second kit texture lands on one output name (`other` the kept
    /// texture's input path).
    TextureNameTaken,
    /// A `Logo/` entry that is no member: a file in a subfolder, or a
    /// name ending in no `_r_ll`/`_r_l`/`_r` role.
    LogoMemberInvalid,
    /// A second `Logo/` member claims one role (`other` the kept
    /// member's input path).
    LogoRoleTaken,
    /// An `.mtl` does not parse even dropping stray text (`error` the
    /// reader's failure).
    MtlUnparsable,
    /// A referee folder's `common/` model no `face.xml` of the referee
    /// names (step 12).
    ModelUnreferenced,
    /// Two locations' files land on one name in a flattened referee
    /// folder, the bytes different (`other` the other file's input path).
    NameTaken,
    /// Two locations' texture files land on one stem in a flattened
    /// referee folder (`other` the other file's input path).
    StemTaken,
    /// A referee folder nests the old layout inside itself
    /// (`face/face/`): the fold would re-create the layout the compiler
    /// refuses.
    NestedLayout,
    /// A referee export's `refs.txt` or `refs list.txt` is not UTF-8: no
    /// `players.txt` can be written.
    RosterNotUtf8,
    /// A second Note-named file sits at the export's root (`other` the
    /// kept Note's path).
    NoteTaken,
    /// No step's folder claims the file: one directly in `Players/` or
    /// below a top-level folder this export kind does not read.
    Unclaimed,
    /// Two inputs land on one output path once renamed or respelled
    /// (`other` the kept input's path).
    PathTaken,
}

impl UnmigratedReason {
    /// The `reason` context's value, as the console prints it.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            UnmigratedReason::SlotInvalid => "slot_invalid",
            UnmigratedReason::SlotTaken => "slot_taken",
            UnmigratedReason::PortraitTaken => "portrait_taken",
            UnmigratedReason::IdInvalid => "id_invalid",
            UnmigratedReason::IdTaken => "id_taken",
            UnmigratedReason::LooseUnplaceable => "loose_unplaceable",
            UnmigratedReason::ConfigNameInvalid => "config_name_invalid",
            UnmigratedReason::ConfigTooDeep => "config_too_deep",
            UnmigratedReason::ConfigTaken => "config_taken",
            UnmigratedReason::ConfigUndecodable => "config_undecodable",
            UnmigratedReason::KitEntryPastNinth => "kit_entry_past_ninth",
            UnmigratedReason::ColorsUnreadable => "colors_unreadable",
            UnmigratedReason::TextureUndecodable => "texture_undecodable",
            UnmigratedReason::TextureNameTaken => "texture_name_taken",
            UnmigratedReason::LogoMemberInvalid => "logo_member_invalid",
            UnmigratedReason::LogoRoleTaken => "logo_role_taken",
            UnmigratedReason::MtlUnparsable => "mtl_unparsable",
            UnmigratedReason::ModelUnreferenced => "model_unreferenced",
            UnmigratedReason::NameTaken => "name_taken",
            UnmigratedReason::StemTaken => "stem_taken",
            UnmigratedReason::NestedLayout => "nested_layout",
            UnmigratedReason::RosterNotUtf8 => "roster_not_utf8",
            UnmigratedReason::NoteTaken => "note_taken",
            UnmigratedReason::Unclaimed => "unclaimed",
            UnmigratedReason::PathTaken => "path_taken",
        }
    }

    /// Every reason, for the uniqueness test.
    #[cfg(test)]
    const ALL: &'static [UnmigratedReason] = &[
        UnmigratedReason::SlotInvalid,
        UnmigratedReason::SlotTaken,
        UnmigratedReason::PortraitTaken,
        UnmigratedReason::IdInvalid,
        UnmigratedReason::IdTaken,
        UnmigratedReason::LooseUnplaceable,
        UnmigratedReason::ConfigNameInvalid,
        UnmigratedReason::ConfigTooDeep,
        UnmigratedReason::ConfigTaken,
        UnmigratedReason::ConfigUndecodable,
        UnmigratedReason::KitEntryPastNinth,
        UnmigratedReason::ColorsUnreadable,
        UnmigratedReason::TextureUndecodable,
        UnmigratedReason::TextureNameTaken,
        UnmigratedReason::LogoMemberInvalid,
        UnmigratedReason::LogoRoleTaken,
        UnmigratedReason::MtlUnparsable,
        UnmigratedReason::ModelUnreferenced,
        UnmigratedReason::NameTaken,
        UnmigratedReason::StemTaken,
        UnmigratedReason::NestedLayout,
        UnmigratedReason::RosterNotUtf8,
        UnmigratedReason::NoteTaken,
        UnmigratedReason::Unclaimed,
        UnmigratedReason::PathTaken,
    ];
}

/// Every code this tool emits, with its severity and its member-facing
/// `when`/`effect`: the tool's own, then the structure pass's
/// (`aesthetics_export::ISSUE_CODES`) in `ISSUE_CODES` order. A structure-pass
/// row copies the Compiler's `when` word for word when the same condition holds
/// on the upgraded export. It uses this table's own `when` where the upgrader's
/// input differs from the upgraded export (`team_name_unknown`, `source_read_failed`,
/// `logo_missing`), or where the Compiler's `when` names what only a compile sees
/// (`portrait_missing`'s installed portraits, `common_link_missing`'s installed CPKs).
/// Every row's `effect` is the upgrade's.
/// The issue severities are the Compiler's catalog's, each run-dependent
/// row taken as the output's own check resolves it — pass-through off, the
/// strict file-type check on — and an E/F row as an Error
/// (`spec/export_upgrader.md` "Message catalog").
const CATALOG: &[(&str, Severity, &str, &str)] = &[
    // The tool's own codes.
    (
        "no_old_export",
        Severity::Error,
        r#"The input holds nothing an old export holds: no Team Note, none of the old format's folders, no `refs.txt` or `refs list.txt`."#,
        r#"Nothing is written."#,
    ),
    (
        "already_upgraded",
        Severity::Error,
        r#"The export is already in the UTW format."#,
        r#"Nothing is written. The Compiler reads it as it is: put it in the exports folder."#,
    ),
    (
        "refs_txt_missing",
        Severity::Error,
        r#"A `refs` export has neither `refs.txt` nor `refs list.txt`, so it holds no roster to migrate."#,
        r#"Nothing is written."#,
    ),
    (
        "export_extract_failed",
        Severity::Error,
        r#"The archive (`.zip` or `.7z`) cannot be opened, or a name inside it cannot be used. The upgrader first takes out what Windows does not allow in a name (a `?`, a space at the end). It then refuses names with nothing left, files that end up with the same name, and paths that lead outside the archive. Exports that are folders keep their names, so on Linux they are refused for any name that Windows does not allow."#,
        r#"Nothing is written. If the message names a file or a folder of the export, give it a name that Windows allows, or rename the folder above it whose name is refused. Otherwise pack the archive again, or unpack it into a folder and upgrade the folder."#,
    ),
    (
        "save_team_name_repeated",
        Severity::Warning,
        r#"The save holds the export's team name on a later team too."#,
        r#"The first team of that name in the save's order is used; the later one is left out."#,
    ),
    (
        "unmigrated_content",
        Severity::Error,
        r#"Content of the input that reached the game, or was clearly meant for it, but that the migration does not carry into the output. Examples: two files or folders claiming one place (a second face folder of one slot, two portraits of one), a whole folder under a name the old format refuses, a Team Note entry whose colors do not read, a kit config that does not decode. "Fixing unmigrated content" in this tool's help lists the causes."#,
        r#"It is not migrated, and the run is not clean, so nothing is written. Fix it in the input and upgrade again."#,
    ),
    (
        "migration_clean",
        Severity::Info,
        r#"The upgrade of this export is clean: no finding is an Error, and nothing was left out that shows in game. Leftovers, `.ftex` files whose `.dds` is kept and models hidden far away do not count."#,
        r#"The upgraded export is written."#,
    ),
    (
        "migration_not_clean",
        Severity::Info,
        r#"The upgrade of this export is not clean: a finding is an Error, or something was left out that shows in game."#,
        r#"Nothing is written. Fix what the findings name in the old export and upgrade again. If a finding names something the old export does not hold, post the report on the /aesco/ server or the divegrass thread."#,
    ),
    (
        "leftover_dropped",
        Severity::Warning,
        r#"Content that never reached a player in game, wherever it sits (a refused portrait, a stray file, a second goalkeeper kit, a file directly in `Faces/`, `Boots/` or `Gloves/`, a model in a gloves folder whose `glove.xml` types it as neither a glove nor a hand, a referee's folder that the export's referee list leaves out, a team color past the fourth in the Team Note)."#,
        r#"It is not written, but the run stays clean."#,
    ),
    (
        "mtl_stray_text_dropped",
        Severity::Info,
        r#"An old `.mtl` held text between its elements, which the compiler cannot read."#,
        r#"The text is dropped as the file is written back."#,
    ),
    (
        "roster_slot_empty",
        Severity::Warning,
        r#"A face folder's slot is empty in the save's roster."#,
        r#"It still becomes its player folder, with no `settings.toml`."#,
    ),
    (
        "merge_kept_shared",
        Severity::Info,
        r#"A player folder and a boots or gloves folder that would merge into it each hold a file at the same path, with different bytes."#,
        r#"The boots or gloves folder is kept shared with a link instead."#,
    ),
    (
        "wearer_assumed",
        Severity::Info,
        r#"In an upgrade without the save, a boots or gloves folder was taken as belonging to the player at its ID's position in the team's old block of 25."#,
        r#"The pairing is reported so it can be checked. If it is wrong, rename the folder, or upgrade with the save the team was made in."#,
    ),
    (
        "wearer_by_name",
        Severity::Warning,
        r#"A boots or gloves folder carries an ID that no player of the team wears in the save, but its name part is the name of a rostered player, in the save or on his face folder, and in the save he wears a custom ID (above 100) that no folder of that kind carries."#,
        r#"The folder goes to every player who wears the save's ID, as if that were its number. Check that it was meant for them."#,
    ),
    (
        "wearer_by_number",
        Severity::Warning,
        r#"A boots or gloves folder nobody wears has a same-numbered folder of the other kind, which was paired with a save ID by name or by order. A player also wears that ID for this kind, with no folder carrying it, so the folder takes it too."#,
        r#"The folder goes to every player who wears the save's ID, as if that were its number. Check that it was meant for them."#,
    ),
    (
        "wearer_by_order",
        Severity::Warning,
        r#"The boots (or the gloves) had as many unworn folders as worn custom IDs no folder carried, so they were paired in order of ID and folder number."#,
        r#"The folder goes to every player who wears the save's ID, as if that were its number. Check that it was meant for them."#,
    ),
    (
        "texture_duplicate_dropped",
        Severity::Warning,
        r#"A folder of the upgraded export held one texture stem twice, a `.dds` beside a `.ftex`, which the compiler would refuse."#,
        r#"The `.ftex` is dropped and the `.dds` kept, and the run stays clean. Check the kept one is the texture meant."#,
    ),
    (
        "kit_without_config",
        Severity::Warning,
        r#"A Team Note kit entry gives a slot no `Kit Configs` config does."#,
        r#"The kit still gets its folder, with its colors and any textures `Kit Textures/` has for it. In a `Full` export the compiler adds the template config, and a placeholder texture if the kit has no main one (`u0XXXp1.dds` for the first kit). In a `Midcup` export the installed kit keeps its config, and only its colors, its icon in the menus and those textures change."#,
    ),
    (
        "config_without_kit_entry",
        Severity::Warning,
        r#"A `Kit Configs` config gives a slot no Team Note kit entry does."#,
        r#"Its `config.toml` is written all the same, so the kit is offered as the old export never offered it. Delete the kit's folder in the upgraded export if the kit should not be offered."#,
    ),
    (
        "kit_texture_copied",
        Severity::Info,
        r#"A kit's config names another texture for a number or name."#,
        r#"That texture was copied into the kit."#,
    ),
    (
        "kit_texture_hoisted",
        Severity::Info,
        r#"A texture every kit folder held with identical bytes."#,
        r#"It was moved to `Kits/all/`, and the kits compile the same without the copies."#,
    ),
    (
        "portrait_conflict",
        Severity::Error,
        r#"A `Portraits/` file and its slot's face-folder portrait differ in bytes, which the compiler would refuse."#,
        r#"The run is not clean, so nothing is written. Keep one portrait in the old export and upgrade again."#,
    ),
    (
        "logo_small_carried",
        Severity::Info,
        r#"The old `_r` small logo is a different drawing."#,
        r#"It is kept as `logo_small.png`."#,
    ),
    (
        "logo_small_dropped",
        Severity::Info,
        r#"The old `_r` small logo is a downscale of the large one."#,
        r#"It is dropped, because the compiler regenerates it. Carry it by hand as `logo_small.png` if it was a variant."#,
    ),
    (
        "logo_fallback",
        Severity::Warning,
        r#"The `Logo/` folder holds no usable `_r_ll` file."#,
        r#"The largest usable image became `logo.png`, and no `logo_small.png` is written."#,
    ),
    (
        "common_reference_kept",
        Severity::Warning,
        r#"An `.mtl` or `.fmdl` reference into the team's `Common/` that names a file the input's `Common/` does not hold, or that a `.common` link cannot stand for (the model's folder already holds a texture or link of that name, or a `.mtl` or `.fmdl` in a subfolder names a Common subfolder)."#,
        r#"It stays a path into the team's Common, in the new spelling `team_common_folder/`. If the folder of the `.mtl` or `.fmdl`, or one above it in the model's folder, holds a texture or link of that name, the model wears that one. Otherwise it wears the one in the export's `Common/`. If that has none either, only an installed CPK can still supply it or, in a referee export for PES 2015 to 2017, the compiler's own referee files."#,
    ),
    (
        "model_far_dropped",
        Severity::Warning,
        r#"A model whose every vertex sits more than 5000 units from the origin, which is how old exports hid a template's default face, hair or glove, by moving the whole model out of view."#,
        r#"It is not written (the compiler would refuse it), but the run stays clean. Boots and gloves folders left with no model hide the boots or hands."#,
    ),
    (
        "antiblur_dropped",
        Severity::Info,
        r#"An `.fmdl` carrying anti-blur copies (duplicate meshes older models added to stay sharp under the game's blur)."#,
        r#"The model is written without them, and its meshes no longer ask for them, so nothing adds them back."#,
    ),
    (
        "custom_model_missing",
        Severity::Error,
        r#"In the save, a rostered player of a `Full` output wears a custom boots or gloves ID (above 100) that no migrated folder claims, and the output gives him no folder."#,
        r#"The run is not clean, so nothing is written. Add the folder to the old export, or take the ID off the player in the save."#,
    ),
    (
        "custom_model_not_worn",
        Severity::Info,
        r#"In the save, a rostered player wears a custom boots or gloves ID that is the number of a folder of the other kind, the save's way of wearing no custom item of the kind."#,
        r#"His `settings.toml` gets the hide ID of the kind (55 for boots, 11 for gloves), which the game also shows as no model."#,
    ),
    (
        "custom_model_unpaired",
        Severity::Error,
        r#"In the save, a rostered player wears a custom boots or gloves ID (above 100) that no boots or gloves folder carries and no rule could pair, while an unworn folder of the kind is left."#,
        r#"The run is not clean, so nothing is written. Rename the folder meant for him to his ID, or take the ID off the player in the save."#,
    ),
    (
        "custom_model_hidden",
        Severity::Warning,
        r#"In the save, a rostered player the output gives a folder wears a custom boots or gloves ID (above 100) that no migrated folder claims."#,
        r#"His `settings.toml` gets the hide ID of its kind (55 for boots, 11 for gloves), which the game shows as no model, the way a face folder carrying his whole body wants it. If a boots or gloves folder was meant, add it to the old export and upgrade again."#,
    ),
    (
        "base_copy_beside_face",
        Severity::Warning,
        r#"In the save, a player who has a face of his own in the export also copies another player's face, and the game may have shown that one."#,
        r#"His own face is kept and the copy is not written. To give him the copied face instead, take the face's files out of his folder in the upgraded export and add there an empty file named after the copied player's ID plus `.copy` (`7511.copy`)."#,
    ),
    (
        "base_copy_of_save_player",
        Severity::Info,
        r#"In the save, a player copies the face of another cup player. The copied player's ID starts with his team's number in this save."#,
        r#"The copy is written with that ID. If the cup you compile for numbers that team otherwise, rename the `.copy` file to the ID the copied player has in that cup."#,
    ),
    (
        "settings_value_refused",
        Severity::Warning,
        r#"In the save, a player's setting has a value that its key in `settings.toml` or `ingame_face.toml` cannot hold."#,
        r#"The key is left out of his file, so a compile gives him the game's default for it."#,
    ),
    (
        "settings_not_generated",
        Severity::Error,
        r#"A player's `settings.toml` could not be generated at all."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "coverage_tag_chosen",
        Severity::Info,
        r#"The coverage tag the output's name took, and what decided it: `flag` for an Export type picked in place of the guess or for `--coverage`, `name` for a tag word the name already carried, `midcup` or `additions` for text the name holds, `default` when it holds neither."#,
        r#"Check the tag is what the export should be. If it is not, pick the other Export type in the export's row (`--coverage` on the command line) and upgrade again. When the tag came from the name (`name`), change the name's second word instead."#,
    ),
    (
        "staging_folder_removed",
        Severity::Info,
        r#"An earlier run's incomplete output folder, the output's name with `.upgrading` appended, was still there when this run started."#,
        r#"It was removed before this run wrote its output."#,
    ),
    // The structure pass's codes, in `ISSUE_CODES` order.
    (
        "nested_folders_fixed",
        Severity::Warning,
        r#"The export's content sits one level too deep, inside a single folder."#,
        r#"Found in the upgraded export. This does not stop the upgrade."#,
    ),
    (
        "nested_root_ambiguous",
        Severity::Error,
        r#"Several folders inside the export each look like its root."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "nested_root_conflict",
        Severity::Error,
        r#"A file at the export's root and one inside the nested folder resolve to the same place."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "players_txt_invalid",
        Severity::Error,
        r#"`players.txt` is not valid UTF-8, or it has no valid line in a referee export."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "refs_txt_ignored",
        Severity::Warning,
        r#"A referee export holds both `players.txt` and the old `refs.txt` name."#,
        r#"Found in the upgraded export. This does not stop the upgrade."#,
    ),
    (
        "source_read_failed",
        Severity::Error,
        r#"A file of the input could not be read after its listing did."#,
        r#"It is not migrated, and the run is not clean, so nothing is written. An unreadable Team Note (it decides the team) or a referee export's `refs.txt` or `refs list.txt` (it decides the roster) stops the run at once."#,
    ),
    (
        "export_empty",
        Severity::Error,
        r#"No usable content was found at the export's root."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "team_name_unknown",
        Severity::Error,
        r#"The Team Note's `Team:` line, or the export's name when there is no such line, is no team name: it is empty, or holds a space or an inner `/`."#,
        r#"Nothing is written. Fix the `Team:` line or rename the export so its first word is the team's name."#,
    ),
    (
        "export_tag_missing",
        Severity::Error,
        r#"A team export's name has neither `Full` nor `Midcup` as its second word."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "export_layout_old",
        Severity::Error,
        r#"The export is in the old layout, which the compiler does not read: it has a root folder named `Kit Configs`, `Kit Textures` or `Other` (kits live in `Kits/`), or it is a referee export with a `Refs list.txt` and no folder in `Players/`."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "players_txt_missing",
        Severity::Error,
        r#"A referee export has no `players.txt` (nor the old `refs.txt` name)."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "players_txt_line_invalid",
        Severity::Error,
        r#"A nonblank line of `players.txt` does not give a slot number and a folder name."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "players_txt_slot_invalid",
        Severity::Error,
        r#"A `players.txt` line's slot is outside 01-23 (teams) or 01-35 (refs)."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "players_txt_slot_duplicate",
        Severity::Error,
        r#"`players.txt` assigns the same slot more than once, so the roster is ambiguous."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "players_txt_target_missing",
        Severity::Error,
        r#"A `players.txt` line names a folder that does not exist. `closest`, if given, is probably the name meant."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "player_unlisted",
        Severity::Warning,
        r#"`players.txt` is present but does not list this player folder, whatever number its name carries."#,
        r#"Found in the upgraded export. The compiler would leave it out, so the run is not clean and nothing is written."#,
    ),
    (
        "player_folder_number_invalid",
        Severity::Error,
        r#"Without `players.txt`, a player folder's name is not a number from 1 to 23, alone or followed by a space or a `-` and the player's name (`05`, `05 Bob`, `05 - Bob`)."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "player_number_duplicate",
        Severity::Error,
        r#"Without `players.txt`, two player folder names claim the same slot."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "file_type_disallowed",
        Severity::Error,
        r#"A file sits where its kind is not allowed, anywhere in a player or shared folder, in a kit folder, or in `Collars/`: its extension is disallowed, it is a `.copy` link in a referee export, or, below a subfolder, it is a marker, a `settings.toml`, an `ingame_face.toml`, a `.copy` link or a per-player file."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "common_file_disallowed",
        Severity::Error,
        r#"A file sits in `Common/` that is not model content (a model, `.mtl`, `materials.toml`, `.skl`, `.fclo`, `.xml`, `.bin`, texture or `.txt` note would be)."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "player_layout_proto",
        Severity::Error,
        r#"A referee export's player folder has a `face/`, `boots/`, `gloves/` or `common/` subfolder directly inside, the layout of older referee exports (in a team export those are ordinary subfolders)."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "shared_link_duplicate",
        Severity::Error,
        r#"A player folder has more than one shared link for a part (face, boots or gloves), counted over the whole folder, subfolders included. Two links naming one folder count once."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "copy_link_duplicate",
        Severity::Error,
        r#"A player folder has `.copy` links to more than one player. Two spellings of one ID count once."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "copy_link_with_face",
        Severity::Error,
        r#"A player folder has a `.copy` link beside a face of the player's own, which the game would not show: an explicit face model (`face_high`, `hair_high` or `oral`, in any format), a `.common` link to one, a `Faces/` link or an `ingame_face.toml`."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "copy_link_id_invalid",
        Severity::Error,
        r#"A `.copy` link's name is not a player's ID (a number other than 0), or is the ID of the player whose folder it is in."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "link_target_missing",
        Severity::Error,
        r#"A link file names a shared folder that does not exist. `closest`, if given, is probably the name meant."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "common_link_missing",
        Severity::Error,
        r#"A `.common` link names a file missing from `Common/` (a `kitN` name or folder stands for its set). `closest`, if given, is probably the name meant."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "link_target_dropped",
        Severity::Error,
        r#"A shared-folder or `.common` link names a target that was left out for its own finding."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "shared_folder_orphaned",
        Severity::Warning,
        r#"A shared `Faces/`, `Boots/` or `Gloves/` folder is linked by no player."#,
        r#"Found in the upgraded export. The compiler would leave it out, so the run is not clean and nothing is written."#,
    ),
    (
        "fpc_conflict",
        Severity::Error,
        r#"A player folder holds both `fpc_on` and `fpc_off`."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "ingame_face_marker_renamed",
        Severity::Error,
        r#"A player folder holds `ingame_face` or `ingame_face.txt`, the in-game face marker's old name. The marker is now `ingame_face.toml`, which also holds the in-game face's keys."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "ingame_face_explicit_face_model",
        Severity::Error,
        r#"A player folder holds `ingame_face.toml` beside an explicit face model (`face_high`, `hair_high` or `oral`, in any format), a `.common` link to one, or a `Faces/` link, and any of them needs the face folder the marker suppresses."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "texture_stem_conflict",
        Severity::Error,
        r#"Two images in one folder share a name, whatever their extensions (`hair.dds` beside `hair.png`, or beside the link `hair.png.common`), or two in `Portraits/` share a number."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "fmdl_name_invalid",
        Severity::Error,
        r#"In PES 2018 to 2021, a model anywhere in a shared `Boots/` or `Gloves/` folder, or one a `.common` link there stands for, has a name that does not resolve to that category's allowed names."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "model_name_invalid",
        Severity::Error,
        r#"In PES 2015 to 2017, a model anywhere in a shared `Boots/` or `Gloves/` folder lacks that category's suffix."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "edithair_unsupported",
        Severity::Error,
        r#"In PES 2015 to 2017, a `face_edithair.xml` or `hair.xml` sits anywhere in a player or shared folder."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "kits_folder_missing",
        Severity::Warning,
        r#"A team's `Full` export has no kits."#,
        r#"Found in the upgraded export. This does not stop the upgrade. The compiler would replace the team's kits with placeholders."#,
    ),
    (
        "kit_folder_invalid",
        Severity::Error,
        r#"A `Kits/` subfolder's name is not a slot (`p1`-`p9`, `g1` or `all`), alone or followed by a space or a `-` and a label (`p1`, `p1 Lakers`, `p1 - Lakers`). `closest`, if given, is probably the name meant."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "kit_slot_duplicate",
        Severity::Error,
        r#"Two `Kits/` subfolders resolve to the same slot (`p1/` and `p1 - Lakers/`)."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "kit_texture_name_invalid",
        Severity::Error,
        r#"A kit texture's name does not carry the `kit` prefix (`kit.dds`, `kit_mask.dds`)."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "kit_layout_conflict",
        Severity::Error,
        r#"A kit folder holds both `pre-fox` and `fox` markers."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "kit_icon_invalid",
        Severity::Warning,
        r#"A kit's `icon_<N>` marker is numbered above 23, or the kit holds two or more (each is reported)."#,
        r#"Found in the upgraded export. The compiler would leave it out, so the run is not clean and nothing is written."#,
    ),
    (
        "kit_all_file_ignored",
        Severity::Warning,
        r#"`Kits/all/` holds something other than kit textures (`config.toml`, `colors.txt`, an `icon_<N>` marker, anything else)."#,
        r#"Found in the upgraded export. The compiler would leave it out, so the run is not clean and nothing is written."#,
    ),
    (
        "kit_all_unused",
        Severity::Warning,
        r#"`Kits/all/` is present, but there is no kit folder to inherit from it."#,
        r#"Found in the upgraded export. This does not stop the upgrade."#,
    ),
    (
        "kit_textures_inherited",
        Severity::Info,
        r#"A kit lacks texture names that `Kits/all/` provides."#,
        r#"Found in the upgraded export. This does not stop the upgrade."#,
    ),
    (
        "portrait_name_invalid",
        Severity::Error,
        r#"A `Portraits/` file is not a texture named by a number from 1 to 23, alone or followed by a space or a `-` and any text (`05.dds`, `05 Bob.png`, `05 - Bob.png`)."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "portrait_missing",
        Severity::Warning,
        r#"In PES 2017 to 2021, a player of an export upgraded as `Full` has no portrait."#,
        r#"Found in the upgraded export. This does not stop the upgrade."#,
    ),
    (
        "logo_missing",
        Severity::Error,
        r#"An export upgraded as `Full` has no logo: the old export has no `Logo/` folder, or nothing in it can be taken as the logo."#,
        r#"The run is not clean, so nothing is written. Put the logo in the old export's `Logo/` folder as `emblem_0XXX_r_ll.png`. If the export only adds to what is installed, it needs no logo: upgrade it as Midcup (`--coverage midcup`), or, when its name already says `Full`, change that word to `Midcup`."#,
    ),
    (
        "logo_file_invalid",
        Severity::Error,
        r#"A root `logo*` file has an unknown tag in its name, is in a format the compiler does not read, or does not decode."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "logo_role_duplicate",
        Severity::Error,
        r#"Two files claim the same logo role (two `logo*`, or two `logo_small*`)."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "logo_small_without_main",
        Severity::Error,
        r#"A `logo_small*` image is present with no main `logo*`."#,
        r#"The run is not clean, so nothing is written."#,
    ),
    (
        "root_file_unexpected",
        Severity::Warning,
        r#"An unknown file or folder sits at the export's root (a stale `wrapper/` beside a usable root included), or a file sits directly inside `Players/`, `Kits/`, `Faces/`, `Boots/` or `Gloves/`, all of which hold only folders."#,
        r#"Found in the upgraded export. The compiler would leave it out, so the run is not clean and nothing is written."#,
    ),
    (
        "notes_found",
        Severity::Info,
        r#"The export's root holds a non-empty `notes.txt`."#,
        r#"Found in the upgraded export. This does not stop the upgrade."#,
    ),
    (
        "notes_encoding_invalid",
        Severity::Error,
        r#"The root `notes.txt` is not valid UTF-8."#,
        r#"The run is not clean, so nothing is written."#,
    ),
];

/// The catalog rows the help's generated Messages topic is rendered from, in `CATALOG`
/// order (`lib.rs` `help`).
pub(crate) fn catalog() -> Vec<CatalogRow> {
    CATALOG
        .iter()
        .map(|row| CatalogRow {
            code: row.0,
            severity: row.1.name(),
            when: row.2,
            effect: row.3,
        })
        .collect()
}

/// The severity `code` is shown at.
fn severity(code: &str) -> Severity {
    CATALOG
        .iter()
        .find(|row| row.0 == code)
        .map(|row| row.1)
        .expect(
            "every code has a catalog row: the catalog test checks `Code::ALL` and `ISSUE_CODES`",
        )
}

/// The message for `code` with its scope, disposition and context fields.
fn message(
    code: &'static str,
    scope: Scope,
    disposition: Disposition,
    context: Vec<(&'static str, String)>,
) -> Message {
    Message {
        code: MessageCode {
            tool_id: TOOL_ID,
            code: Cow::Borrowed(code),
        },
        severity: severity(code),
        disposition,
        scope,
        context: context
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    }
}

/// A message for one of the tool's own codes.
pub(crate) fn tool_message(
    code: Code,
    scope: Scope,
    disposition: Disposition,
    context: Vec<(&'static str, String)>,
) -> Message {
    message(code.as_str(), scope, disposition, context)
}

/// `unmigrated_content` on `scope` with `disposition` (step 10): `reason`
/// names the cause first in the context; `other`, the other candidate's
/// input path, follows where two candidates claim one place; the site's
/// own context (`line`, `error`) last.
pub(crate) fn unmigrated(
    scope: Scope,
    disposition: Disposition,
    reason: UnmigratedReason,
    other: Option<String>,
    context: Vec<(&'static str, String)>,
) -> Message {
    let mut context = context;
    if let Some(other) = other {
        context.insert(0, ("other", other));
    }
    context.insert(0, ("reason", reason.as_str().to_owned()));
    tool_message(Code::UnmigratedContent, scope, disposition, context)
}

/// `export_extract_failed` on `export_id` for `failure`: the archive does not
/// open or its listing is refused, nothing is written (`path`, `error`).
pub(crate) fn extract_failed(export_id: ExportId, failure: SourceFailure) -> Message {
    tool_message(
        Code::ExportExtractFailed,
        Scope::Export { export_id },
        Disposition::DropExport,
        vec![("path", failure.path), ("error", failure.error)],
    )
}

/// `source_read_failed`: the file at `failure.path` did not read after the
/// listing did, `disposition` what becomes of it (`path`, `error`). A shared
/// code — one of `ISSUE_CODES` — so it has no `Code` variant and takes the
/// catalog's row.
pub(crate) fn read_failed(
    export_id: ExportId,
    failure: SourceFailure,
    disposition: Disposition,
) -> Message {
    let scope = Scope::File {
        export_id,
        path: vtree::ScopePath::new(&failure.path)
            .expect("a source path was checked when the export opened"),
    };
    message(
        "source_read_failed",
        scope,
        disposition,
        vec![("path", failure.path), ("error", failure.error)],
    )
}

/// `team_name_unknown`: the `Team:` value or the export name's first word is
/// no team name, the `Team:` line's file or the export named (`name`, the
/// value as written). A shared
/// code — one of `ISSUE_CODES` — so it has no `Code` variant and takes the
/// catalog's row.
pub(crate) fn team_name_unknown(scope: Scope, name: String) -> Message {
    message(
        "team_name_unknown",
        scope,
        Disposition::DropExport,
        vec![("name", name)],
    )
}

/// The message for one shared-validation issue of the output export
/// `export_id`: the issue's scope placed in that export, its effective
/// disposition, and its severity from the catalog.
pub(crate) fn issue_message(issue: &ValidationIssue, export_id: ExportId) -> Message {
    let scope = match &issue.scope {
        IssueScope::Export => Scope::Export { export_id },
        IssueScope::Folder(path) => Scope::Folder {
            export_id,
            path: path.clone(),
        },
        IssueScope::File(path) => Scope::File {
            export_id,
            path: path.clone(),
        },
        IssueScope::RosterEntry { file, line, slot } => Scope::RosterEntry {
            export_id,
            file: file.clone(),
            line: *line,
            slot: *slot,
        },
    };
    let disposition = match issue.disposition {
        aesthetics_export::Disposition::Keep => Disposition::Keep,
        aesthetics_export::Disposition::DropFile => Disposition::DropFile,
        aesthetics_export::Disposition::DropSlot => Disposition::DropSlot,
        aesthetics_export::Disposition::DropFolder => Disposition::DropFolder,
        aesthetics_export::Disposition::DropExport => Disposition::DropExport,
    };
    let context: Vec<(&'static str, String)> = issue
        .context
        .iter()
        .map(|(key, value)| (*key, value.clone()))
        .collect();
    message(issue.code, scope, disposition, context)
}

#[cfg(test)]
mod tests {
    use aesthetics_export::ISSUE_CODES;

    use super::*;

    #[test]
    fn every_issue_code_and_every_own_code_has_exactly_one_catalog_row() {
        for code in ISSUE_CODES {
            let rows = CATALOG.iter().filter(|(known, ..)| known == code).count();
            assert_eq!(rows, 1, "{code}");
        }
        for code in Code::ALL {
            let rows = CATALOG
                .iter()
                .filter(|(known, ..)| *known == code.as_str())
                .count();
            assert_eq!(rows, 1, "{}", code.as_str());
        }
        // The other direction: no row names a code nothing emits.
        for (code, ..) in CATALOG {
            assert!(
                Code::ALL.iter().any(|known| known.as_str() == *code) || ISSUE_CODES.contains(code),
                "catalog row {code} is no code"
            );
        }
        for (index, (code, ..)) in CATALOG.iter().enumerate() {
            assert!(
                CATALOG[index + 1..].iter().all(|(other, ..)| other != code),
                "duplicate row: {code}"
            );
        }
    }

    #[test]
    fn each_code_has_the_catalogs_severity() {
        for (code, expected) in [
            ("migration_clean", Severity::Info),
            ("migration_not_clean", Severity::Info),
            ("leftover_dropped", Severity::Warning),
            ("mtl_stray_text_dropped", Severity::Info),
            ("unmigrated_content", Severity::Error),
            ("no_old_export", Severity::Error),
            ("export_extract_failed", Severity::Error),
            ("root_file_unexpected", Severity::Warning),
            ("file_type_disallowed", Severity::Error),
            ("common_file_disallowed", Severity::Error),
            ("export_empty", Severity::Error),
            ("team_name_unknown", Severity::Error),
            ("save_team_name_repeated", Severity::Warning),
            ("nested_folders_fixed", Severity::Warning),
            ("kit_textures_inherited", Severity::Info),
            ("logo_missing", Severity::Error),
            ("portrait_missing", Severity::Warning),
        ] {
            assert_eq!(severity(code), expected, "{code}");
        }
    }

    #[test]
    fn no_own_code_is_also_an_issue_code() {
        for code in Code::ALL {
            assert!(!ISSUE_CODES.contains(&code.as_str()), "{}", code.as_str());
        }
    }

    #[test]
    fn read_failed_is_a_file_scoped_error_naming_the_path_and_reason() {
        let failure = crate::source::SourceFailure {
            path: "co Note.txt".to_owned(),
            error: "denied".to_owned(),
        };
        let message = read_failed(ExportId(1), failure, Disposition::DropExport);
        assert_eq!(message.code.tool_id, "export-upgrader");
        assert_eq!(message.code.code, "source_read_failed");
        assert_eq!(message.severity, Severity::Error);
        assert_eq!(message.disposition, Disposition::DropExport);
        assert_eq!(
            message.scope,
            Scope::File {
                export_id: ExportId(1),
                path: vtree::ScopePath::new("co Note.txt").unwrap()
            }
        );
        assert_eq!(
            message.context,
            vec![
                ("path".to_owned(), "co Note.txt".to_owned()),
                ("error".to_owned(), "denied".to_owned())
            ]
        );
    }

    #[test]
    fn a_message_carries_its_code_severity_scope_and_context() {
        let message = unmigrated(
            Scope::File {
                export_id: ExportId(1),
                path: vtree::ScopePath::new("Other/readme.txt").unwrap(),
            },
            Disposition::DropFile,
            UnmigratedReason::Unclaimed,
            None,
            vec![],
        );
        assert_eq!(message.code.tool_id, "export-upgrader");
        assert_eq!(message.code.code, "unmigrated_content");
        assert_eq!(message.severity, Severity::Error);
    }

    #[test]
    fn unmigrated_places_reason_then_other_then_the_sites_fields() {
        let message = unmigrated(
            Scope::File {
                export_id: ExportId(1),
                path: vtree::ScopePath::new("Kit Configs/714/XXX_DEF_1st_realUni.bin").unwrap(),
            },
            Disposition::DropFile,
            UnmigratedReason::ConfigTaken,
            Some("Kit Configs/XXX_DEF_1st_realUni.bin".to_owned()),
            vec![("error", "denied".to_owned())],
        );
        assert_eq!(
            message.context,
            vec![
                ("reason".to_owned(), "config_taken".to_owned()),
                (
                    "other".to_owned(),
                    "Kit Configs/XXX_DEF_1st_realUni.bin".to_owned()
                ),
                ("error".to_owned(), "denied".to_owned()),
            ]
        );
        // Without a second candidate `other` is absent, not empty.
        let message = unmigrated(
            Scope::Run,
            Disposition::DropFile,
            UnmigratedReason::ColorsUnreadable,
            None,
            vec![("line", "- 2nd: blue".to_owned())],
        );
        assert_eq!(
            message.context,
            vec![
                ("reason".to_owned(), "colors_unreadable".to_owned()),
                ("line".to_owned(), "- 2nd: blue".to_owned()),
            ]
        );
    }

    #[test]
    fn every_reason_names_one_cause_in_snake_case() {
        let mut seen = std::collections::BTreeSet::new();
        for reason in UnmigratedReason::ALL {
            let value = reason.as_str();
            assert!(
                !value.is_empty()
                    && value
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
                "{value} is not snake_case"
            );
            assert!(seen.insert(value), "duplicate reason value: {value}");
        }
    }

    #[test]
    fn the_unmigrated_content_page_lists_every_reason_once() {
        // A list item's head is a line `- `<head>`; the page is the member's
        // index of the causes, so each reason is exactly one item and no
        // backticked snake_case head is anything else.
        let page = include_str!("../help/03_unmigrated_content.md");
        let heads: Vec<&str> = page
            .lines()
            .filter_map(|line| line.strip_prefix("- `"))
            .filter_map(|item| item.split('`').next())
            .collect();
        for reason in UnmigratedReason::ALL {
            let count = heads
                .iter()
                .filter(|head| **head == reason.as_str())
                .count();
            assert_eq!(count, 1, "{}", reason.as_str());
        }
        for head in heads {
            let snake_case = head
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
            assert!(
                !snake_case
                    || UnmigratedReason::ALL
                        .iter()
                        .any(|reason| reason.as_str() == head),
                "`{head}` is a backticked snake_case head but no reason"
            );
        }
    }

    #[test]
    fn every_catalog_row_carries_its_member_facing_text() {
        for (code, _, when, effect) in CATALOG {
            assert!(!when.is_empty() && !effect.is_empty(), "{code}");
        }
    }

    #[test]
    fn the_help_chapter_lists_the_whole_catalog_in_order() {
        use studio_core::StudioTool;

        let help = crate::Tool::new().help();
        let codes: Vec<&str> = help.messages.iter().map(|row| row.code).collect();
        let catalog: Vec<&str> = CATALOG.iter().map(|row| row.0).collect();
        assert_eq!(codes, catalog);
    }

    #[test]
    fn a_rows_text_is_written_for_a_member() {
        let row = CATALOG.iter().find(|row| row.0 == "no_old_export").unwrap();
        assert_eq!(
            row.2,
            "The input holds nothing an old export holds: no Team Note, none of the old format's folders, no `refs.txt` or `refs list.txt`."
        );
        assert_eq!(row.3, "Nothing is written.");
        // A structure-pass row takes the Compiler's `when` cell word for word
        // (pinned here: the same text as `team_compiler`'s catalog row of the code) and
        // the upgrader's own `effect`, unless this tool's own table describes the row
        // (`team_name_unknown`, `source_read_failed`).
        let row = CATALOG
            .iter()
            .find(|row| row.0 == "nested_folders_fixed")
            .unwrap();
        assert_eq!(
            row.2,
            "The export's content sits one level too deep, inside a single folder."
        );
        assert_eq!(
            row.3,
            "Found in the upgraded export. This does not stop the upgrade."
        );
        let row = CATALOG
            .iter()
            .find(|row| row.0 == "team_name_unknown")
            .unwrap();
        assert_eq!(
            row.3,
            "Nothing is written. Fix the `Team:` line or rename the export so its first word is the team's name."
        );
        // `file_type_disallowed` takes the compiler's `when` too; the effect is the
        // run's verdict, the strict check the upgrade's validation runs making it an Error.
        let row = CATALOG
            .iter()
            .find(|row| row.0 == "file_type_disallowed")
            .unwrap();
        assert_eq!(
            row.2,
            "A file sits where its kind is not allowed, anywhere in a player or shared folder, in a kit folder, or in `Collars/`: its extension is disallowed, it is a `.copy` link in a referee export, or, below a subfolder, it is a marker, a `settings.toml`, an `ingame_face.toml`, a `.copy` link or a per-player file."
        );
        assert_eq!(row.3, "The run is not clean, so nothing is written.");
    }

    // The window and the log print the `closest` field as it is, so the text says what it is.
    #[test]
    fn a_missing_name_s_text_says_what_closest_is() {
        for code in [
            "players_txt_target_missing",
            "link_target_missing",
            "common_link_missing",
            "kit_folder_invalid",
        ] {
            let row = CATALOG.iter().find(|row| row.0 == code).unwrap();
            assert!(
                row.2
                    .ends_with(" `closest`, if given, is probably the name meant."),
                "{code}: {}",
                row.2
            );
        }
    }
}
