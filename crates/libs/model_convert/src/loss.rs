//! What a conversion could not carry, or had to decide: findings with stable codes, mirroring
//! `fmdl::check`'s shape minus severity — every loss is informational; the consuming tool's
//! message catalog decides.
//!
//! Codes, in the order the importers and exporters can emit them:
//!
//! - `bone_matrix_unknown` (Bone): no companion SKL and the name is in none of PES21's
//!   template tables; the identity matrix is used.
//! - `bone_slot_dropped` (Mesh): a weighted slot past the mesh's bone group was zeroed and
//!   the vertex renormalized; `detail` is how many slots were dropped.
//! - `material_family_approximated` (Material): `InferredFamily::approximate` — no shader
//!   rule named the shader and the family is the closest fit.
//! - `material_split_by_flags` (Material): meshes of one FMDL material instance carried
//!   different flags, so the instance split; `detail` is the new material's name.
//! - `material_texture_unused` (Material): a canonical role the target format has no sampler
//!   for (`detail` is the role), or a native sampler of the other engine's material table
//!   the target resolver does not carry (`detail` is the sampler name).
//! - `material_parameter_dropped` (Material): a native parameter of the other engine's
//!   material table the target resolver does not carry; `detail` is the parameter name.
//! - `sampler_settings_defaulted` (Material): a stored `.mtl` sampler name with no stored
//!   settings table; it exports with the all-`None` defaults and `detail` is the name.
//! - `vertex_bitangents_dropped` (Mesh): FMDL has no bitangent attribute.
//! - `dummy_texture_added` (Material): a `Shaded`/`Metal` material missing its normal or
//!   specular map got the game's dummy; `detail` is the sampler name.
//! - `native_field_dropped` (Model, Mesh, Bone or Material): a field the IR or the
//!   target format has no home for was non-default; `detail` names it. Covers `.model`
//!   fields, a normal or tangent `w != 1.0` a `.model` cannot carry (`"normal_w"`/
//!   `"tangent_w"`), the FMDL's redundant local-space `"bone_matrices"`, an SKL parent
//!   disagreeing with the FMDL's (`"skl_parent"` — the FMDL's wins), and the Fox
//!   shadow-flag bit a `.mtl` cannot express (`"no_shadow_cast"`).
//! - `bone_folded_for_version` (Bone): a bone the target version lacks, or whose name is
//!   another bone's there, folded onto the bone the fold table names; `detail` is
//!   `"<bone> -> <target>"`.
//! - `bone_folded_by_position` (Bone): no fold-table entry, so the bone folded onto the
//!   nearest target body bone by rest position — a guess the user should hear about;
//!   `detail` is `"<bone> -> <target>"`.
//! - `skeleton_retargeted` (Model): bones re-bound to the target version's rest pose;
//!   `detail` is how many bones moved.
//! - `static_bone_added` (Mesh): an unskinned mesh was weighted to the `static` bone an
//!   FMDL needs (FMDL binds every vertex).
//! - `weight_clamped` (Mesh): a weight lane above `1.0 + 1e-6` was clamped to the `u8`
//!   FMDL weight's 255 (below that the excess is `f32` noise and clamps silently);
//!   `detail` is how many vertices carried one.
//! - `empty_mesh_bone_group_dropped` (Mesh): a vertexless mesh's bone group was written
//!   empty — it skins nothing (a face export's marker mesh carries a whole-skeleton
//!   group as data); `detail` is the dropped group size.

/// What a finding is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    /// The model as a whole.
    Model,
    /// The mesh at this index.
    Mesh(usize),
    /// The material at this index.
    Material(usize),
    /// The bone at this index.
    Bone(usize),
}

/// Something a conversion could not carry, or had to decide; the consuming tool maps `code`
/// to its message catalog. Never an error: the output is valid, just not identical.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The stable finding code.
    pub code: &'static str,
    /// What it is about.
    pub subject: Subject,
    /// The name or count the message needs (a bone name, a material name, a vertex count);
    /// empty when the subject says it all.
    pub detail: String,
}
