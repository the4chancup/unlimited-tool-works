use studio_core::Scope;

use teams_list::TeamName;

use super::*;

/// The resolved team, `/co/`.
fn team() -> Identity {
    Identity::Team {
        name: TeamName::new("co").unwrap(),
    }
}

/// A referee export's identity.
fn refs() -> Identity {
    Identity::Referees
}

/// The resolved team `/vg/`.
fn vg() -> Identity {
    Identity::Team {
        name: TeamName::new("vg").unwrap(),
    }
}

/// A `.mtl` of one material holding one sampler per `paths` entry.
fn mtl(paths: &[&str]) -> Vec<u8> {
    let samplers: String = paths
            .iter()
            .map(|path| {
                format!("        <sampler name=\"DiffuseMap\" path=\"{path}\" srgb=\"1\" minfilter=\"linear\" magfilter=\"linear\" uaddr=\"clamp\" vaddr=\"clamp\"/>\n")
            })
            .collect();
    format!(
            "<materialset>\n    <material name=\"face_phong\" shader=\"Wrinkle_Face\">\n{samplers}    </material>\n</materialset>\n"
        )
        .into_bytes()
}

/// An FMDL of the `konami_highneck` fixture with its four texture
/// entries set from `entries` (`(directory, file_name)` pairs, in
/// table order).
fn fmdl(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut file = FmdlFile::read(include_bytes!(
        "../../../../libs/fmdl/tests/fixtures/konami_highneck.fmdl"
    ))
    .unwrap();
    let mut entries = entries.iter();
    fmdl::ops::paths::rewrite_texture_paths(&mut file, |path| {
        if let Some((directory, name)) = entries.next() {
            path.directory = (*directory).to_owned();
            path.file_name = (*name).to_owned();
        }
    })
    .unwrap();
    file.write()
}

/// The `(directory, file_name)` entries of `output`'s written FMDL.
fn fmdl_paths(rewrites: &MaterialRewrites, output: &str) -> Vec<(String, String)> {
    let (_, bytes) = rewrites
        .written
        .iter()
        .find(|(path, _)| path == output)
        .expect("the FMDL was rewritten");
    let file = FmdlFile::read(bytes).unwrap();
    fmdl::ops::paths::texture_paths(&file)
        .unwrap()
        .iter()
        .map(|path| (path.directory.clone(), path.file_name.clone()))
        .collect()
}

/// `material_references` for the team `/co/` over `copies` and `common`,
/// each `.mtl`'s bytes behind `read`; a listed copy without bytes is a
/// test bug.
fn plan(copies: &[(&str, &str)], common: &[&str], bytes: &[(&str, &[u8])]) -> MaterialRewrites {
    plan_for(&team(), copies, common, bytes)
}

/// `plan` for an export of `identity`.
fn plan_for(
    identity: &Identity,
    copies: &[(&str, &str)],
    common: &[&str],
    bytes: &[(&str, &[u8])],
) -> MaterialRewrites {
    let copies: Vec<(String, String)> = copies
        .iter()
        .map(|(from, to)| ((*from).to_owned(), (*to).to_owned()))
        .collect();
    let common: Vec<String> = common.iter().map(|file| (*file).to_owned()).collect();
    let bytes: BTreeMap<&str, &[u8]> = bytes.iter().copied().collect();
    material_references(&copies, &common, identity, |path| {
        bytes
            .get(path)
            .map(|bytes| Ok(bytes.to_vec()))
            .unwrap_or_else(|| panic!("a listed copy has no bytes: {path}"))
    })
}

/// The one output path's `.mtl` text, parsed back.
fn written_text(rewrites: &MaterialRewrites, output: &str) -> String {
    let (_, bytes) = rewrites
        .written
        .iter()
        .find(|(path, _)| path == output)
        .expect("the .mtl was rewritten");
    String::from_utf8(bytes.clone()).unwrap()
}

/// The finding codes of `rewrites`, in order.
fn codes(rewrites: &MaterialRewrites) -> Vec<&str> {
    rewrites
        .findings
        .iter()
        .map(|m| m.code.code.as_ref())
        .collect()
}

mod common;
mod fmdl_references;
mod mtl;
mod referees;
