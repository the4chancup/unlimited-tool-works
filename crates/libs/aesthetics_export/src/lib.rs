//! The Studio aesthetics export format as a source-neutral object model: the
//! consumer supplies a canonical listing of one export source (folder, ZIP or
//! 7z — this crate owns no I/O), and the crate parses it into a draft, decides
//! each structural issue's disposition, and projects the sanitized export the
//! consumers compile or repair from.
//!
//! Five consumers (the Compiler, Export upgrader, Kit config editor, Refs
//! arranger, Team Creator) read this crate, so its layout is organized by the
//! progression stage a consumer can stop at.

mod colors_txt;
mod conventions;
mod listing;
mod parse;
mod resolve;
mod slots;
#[cfg(any(test, feature = "test-support"))]
pub mod test_exports;
#[cfg(test)]
mod testing;
mod validate;

pub use colors_txt::{ColorLineRefusal, ColorsTxt, RefusedColorLine, TEAM_COLORS, read_colors_txt};
pub use conventions::{
    FileKind, KitToken, LegacyKitToken, Marker, MetadataFile, ModelFormat, ModelSuffix, SharedKind,
    classify, common_link_name, common_link_target, ends_with_name, folder_player_name,
    folder_slot, is_os_artifact, is_player_singleton, is_small_metadata, is_txt_note, kit_folder,
    kit_path_token, kit_set_member, kit_token, kit_token_starts, legacy_kit_tokens, mips_alpha,
    misplaced_type, model_suffix, split_folder_name, texture_extensions, variant_path,
    variant_stem, without_kit_token, without_platform,
};
pub use listing::{CanonicalListing, ListedEntry, ListedKind, SmallMetadata, ValidationContext};
pub use parse::{
    AestheticsExportDraft, ExportCoverage, ExportKind, FileDescriptor, FolderDraft,
    ParsedAestheticsExport, RawRoster, RawRosterEntry, SourceError, coverage, parse_listing,
    roster_entries, split_after_first_word, tagged_name, team_name,
};
pub use resolve::{ExportIdentity, IdentityError, ResolvedAestheticsExport};
pub use slots::{PlayerSlot, RefSlot};
pub use validate::{
    ContentFinding, DEFAULT_KIT_ICON, Disposition, FpcDirective, ISSUE_CODES, IssueScope,
    KitFolder, KitLayout, KitTexture, KitTextureSource, KitsFolder, LogoFile, LogoFiles, LogoFit,
    PlayerFolder, PlayerIndex, RootArtifacts, SharedLink, SharedModelFolder,
    ValidatedAestheticsExport, ValidatedRoster, ValidationIssue, ValidationReport,
    common_link_files, is_portrait_name, is_referee_marker, kit_textures, logo_parts,
    portrait_slot,
};
