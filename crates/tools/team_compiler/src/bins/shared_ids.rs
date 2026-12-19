//! A compiled CPK's record of which shared boots or gloves folder of a team took which of the
//! team's block's shared IDs: `unlimited-tool-works/shared_ids/<team_id>.toml`, a path no game
//! reads. A `Midcup` export numbered on its own would give a new folder the ID an
//! absent folder holds in the main CPK, so every compiled CPK carries the record its team's
//! IDs came from and a `Midcup` compiled over it keeps them.

use std::collections::BTreeMap;

use aesthetics_export::SharedKind;
use anyhow::Context;

/// One team's shared-IDs record: per kind, the shared ID each folder holds, the folder's name
/// under its own spelling.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SharedIds {
    /// The shared boots IDs taken.
    pub(crate) boots: BTreeMap<u16, String>,
    /// The shared gloves IDs taken.
    pub(crate) gloves: BTreeMap<u16, String>,
}

impl SharedIds {
    /// `bytes` as a team's record: UTF-8 TOML with a `[boots]` and a `[gloves]` table of
    /// shared ID to folder name, each table read as empty when absent. A file that does not
    /// parse is as unreadable as a bin that does not (the walk's `installed_bin_unreadable`).
    pub(crate) fn read(bytes: &[u8]) -> anyhow::Result<SharedIds> {
        let text = String::from_utf8(bytes.to_vec()).context("not UTF-8")?;
        let table: toml::Table = text.parse().context("not TOML")?;
        Ok(SharedIds {
            boots: table_of(&table, "boots")?,
            gloves: table_of(&table, "gloves")?,
        })
    }

    /// The record's bytes in the file's layout: the comment line, then the `[boots]` and
    /// `[gloves]` tables, each written even when empty.
    pub(crate) fn write(&self) -> Vec<u8> {
        let mut text = "# Written by the Compiler; do not edit.\n".to_owned();
        for (name, table) in [("boots", &self.boots), ("gloves", &self.gloves)] {
            text.push_str(&format!("[{name}]\n"));
            for (id, folder) in table {
                text.push_str(&format!("{id} = {}\n", toml::Value::from(folder.as_str())));
            }
        }
        text.into_bytes()
    }

    /// Whether neither kind's table names a folder: a `Midcup` over no installed record
    /// writes none rather than an empty one, which a later `Midcup` would read as "no shared
    /// folders".
    pub(crate) fn is_empty(&self) -> bool {
        self.boots.is_empty() && self.gloves.is_empty()
    }

    /// The record's table of `kind`, boots or gloves; a shared face takes no shared ID, so
    /// the record has none for it.
    pub(crate) fn of(&self, kind: SharedKind) -> &BTreeMap<u16, String> {
        match kind {
            SharedKind::Boots => &self.boots,
            SharedKind::Gloves => &self.gloves,
            SharedKind::Face => unreachable!("a shared face takes no shared ID"),
        }
    }

    /// The record's table of `kind`, to be written into.
    fn of_mut(&mut self, kind: SharedKind) -> &mut BTreeMap<u16, String> {
        match kind {
            SharedKind::Boots => &mut self.boots,
            SharedKind::Gloves => &mut self.gloves,
            SharedKind::Face => unreachable!("a shared face takes no shared ID"),
        }
    }

    /// This record as the export's compile writes it, `assigned` (shared ID, the folder's
    /// name under its own spelling) merged into `kind`'s table: a folder named there already,
    /// names compared case-folded, is rewritten under the export's spelling, and every other
    /// entry, an absent folder's included, kept.
    pub(crate) fn extended(&self, kind: SharedKind, assigned: &[(u16, String)]) -> SharedIds {
        let mut record = self.clone();
        let table = record.of_mut(kind);
        for (id, name) in assigned {
            let folded = vtree::fold_name(name);
            table.retain(|_, held| vtree::fold_name(held) != folded);
            table.insert(*id, name.clone());
        }
        record
    }
}

/// `table`'s `[name]` table as shared ID to folder name: empty when absent, an error when it
/// is no table, a key is no shared ID or a value no folder name.
fn table_of(table: &toml::Table, name: &str) -> anyhow::Result<BTreeMap<u16, String>> {
    let Some(value) = table.get(name) else {
        return Ok(BTreeMap::new());
    };
    let entries = value
        .as_table()
        .with_context(|| format!("[{name}] is not a list of shared IDs and folder names"))?;
    entries
        .iter()
        .map(|(key, value)| {
            let id: u16 = key
                .parse()
                .with_context(|| format!("in [{name}], {key} is not a shared ID"))?;
            let folder = value
                .as_str()
                .with_context(|| format!("in [{name}], {key}'s value is not a folder name"))?;
            Ok((id, folder.to_owned()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn a_record_with_both_tables_round_trips_through_write_and_read() {
        let record = SharedIds {
            boots: BTreeMap::from([(644, "adidas".to_owned()), (645, "Crocs".to_owned())]),
            gloves: BTreeMap::from([(646, "Birk".to_owned()), (647, "Grip".to_owned())]),
        };

        let read = SharedIds::read(&record.write()).unwrap();

        assert_eq!(read, record);
    }

    #[test]
    fn read_refuses_a_key_that_is_not_a_shared_id_and_a_value_that_is_not_a_folder_name() {
        let not_an_id = SharedIds::read(b"[boots]\nadidas = \"Crocs\"\n").unwrap_err();
        assert!(
            format!("{not_an_id:#}").contains("is not a shared ID"),
            "{not_an_id:#}"
        );
        let not_a_folder = SharedIds::read(b"[gloves]\n1 = 5\n").unwrap_err();
        assert!(
            format!("{not_a_folder:#}").contains("is not a folder name"),
            "{not_a_folder:#}"
        );
    }

    // A hand-edited record can hold two spellings of one folder; the merge keeps the
    // assigned ID alone of them and every unrelated entry.
    #[test]
    fn a_record_with_two_spellings_of_one_folder_keeps_the_assigned_id_alone() {
        let record = SharedIds {
            boots: BTreeMap::from([
                (640, "adidas".to_owned()),
                (645, "Crocs".to_owned()),
                (650, "crocs".to_owned()),
            ]),
            ..SharedIds::default()
        };

        let extended = record.extended(SharedKind::Boots, &[(645, "Crocs".to_owned())]);

        assert_eq!(
            extended.boots,
            BTreeMap::from([(640, "adidas".to_owned()), (645, "Crocs".to_owned())])
        );
    }
}
