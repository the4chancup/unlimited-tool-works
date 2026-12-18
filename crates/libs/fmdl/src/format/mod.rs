//! The `format/` half of `fmdl`: pure codecs that reproduce what PES reads
//! and writes, with no interpretation of the data inside the blocks.

pub(crate) mod container;
pub(crate) mod f16;
mod file;
pub mod records;
mod skl;
mod vertex;

pub use container::{ByteBlock, RecordBlock};
pub use file::FmdlFile;
pub use skl::{SklBone, SklFile};
pub use vertex::MeshVertices;
pub(crate) use vertex::{DatumFormat, DatumType, same_uv_bits};

/// Narrows a table count or index to the format's u16 field.
pub(crate) fn table_u16(what: &'static str, count: usize) -> Result<u16, FmdlError> {
    u16::try_from(count).map_err(|_| FmdlError::TableOverflow { what, count })
}

/// Why a byte buffer is not a readable FMDL or SKL.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum FmdlError {
    /// The buffer ends before a structure that points past it.
    #[error("fmdl is truncated")]
    Truncated,
    /// Wrong `FMDL` magic.
    #[error("invalid fmdl magic")]
    BadMagic,
    /// A section's descriptor table names the same block id twice.
    #[error("duplicate section {section} block {id}")]
    DuplicateBlock {
        /// 0 for the record section, 1 for the raw-data section.
        section: u8,
        /// The block id that appeared twice.
        id: u32,
    },
    /// The SKL magic field is not the format's constant 12.
    #[error("invalid skl magic: {0}")]
    BadSklMagic(u32),
    /// The SKL record size field is not the format's constant 56.
    #[error("invalid skl record size: {0}")]
    BadSklRecordSize(u32),
    /// An SKL bone name is not UTF-8 or has no terminating NUL in the file.
    #[error("invalid skl bone name")]
    InvalidName,
    /// A string descriptor or its index points at data the file does not
    /// hold.
    #[error("invalid string reference {index}")]
    BadStringReference {
        /// The index into the strings block that failed.
        index: usize,
    },
    /// A string descriptor's span is not UTF-8.
    #[error("invalid utf-8 in fmdl string")]
    InvalidUtf8,
    /// A vertex datum type or storage format the FMDL format does not
    /// define, or a pairing it rejects.
    #[error("unsupported vertex format: datum type {datum_type}, format {datum_format}")]
    UnsupportedVertexFormat {
        /// The raw datum type byte.
        datum_type: u8,
        /// The raw datum format byte.
        datum_format: u8,
    },
    /// A vertex format that names known types but combines them wrongly.
    #[error("invalid vertex format: {0}")]
    InvalidVertexFormat(&'static str),
    /// An index into one of the file's tables points past its end.
    #[error("invalid {what} reference {index}")]
    BadReference {
        /// Which table the index names.
        what: &'static str,
        /// The offending index.
        index: usize,
    },
    /// Data handed to an encoder or an op does not fit the mesh or model
    /// it describes (counts, attribute set, owner or parent maps).
    #[error("vertex data mismatch: {0}")]
    VertexMismatch(&'static str),
    /// A split group's combined mesh references more than 65536 distinct
    /// vertices; its faces cannot be indexed in `u16`.
    #[error("a combined split mesh references more than 65536 vertices")]
    SplitTooLarge,
    /// A split group's components cannot be one mesh — their vertex layout
    /// or a field the combined mesh has one of (material, flags, anti-blur,
    /// bounding box) disagree, or their bones together pass 256; the group
    /// stays split.
    #[error("split components are not one mesh: {0}")]
    SplitIncompatible(&'static str),
    /// A bone or mesh group parent chain loops back on itself.
    #[error("parent cycle in {0}")]
    ParentCycle(&'static str),
    /// A mesh belongs to two mesh groups or to none.
    #[error("bad mesh group assignment: {0}")]
    BadMeshGroupAssignment(&'static str),
    /// A mesh's bone group holds more than the format's 32 entries.
    #[error("too many bones in bone group: {0}")]
    TooManyBones(usize),
    /// A mesh holds more vertices than the format's u16 count allows.
    #[error("too many vertices in mesh: {0}")]
    TooManyVertices(usize),
    /// A table or string grew past the format's u16 index or length field.
    #[error("fmdl table overflow: {what} has {count} entries")]
    TableOverflow {
        /// Which table or field overflowed.
        what: &'static str,
        /// The count that did not fit.
        count: usize,
    },
    /// A mesh's face-index record declares a vertex count that is not a
    /// whole number of triangles.
    #[error("mesh {mesh}'s face-index record count is not a multiple of 3")]
    FaceCount {
        /// The mesh whose face-index record failed.
        mesh: usize,
    },
}
