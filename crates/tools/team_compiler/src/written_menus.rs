//! What only a compile finds out of its kits' menu colors, kept for the window's cells.

use std::collections::BTreeMap;
use std::sync::Mutex;

use kit_config::KitSlot;
use studio_core::ExportId;

use crate::bins::KitMenu;

/// The menu icon and colors of each kit in the `UniColor.bin` a compile wrote, by the export of
/// the kit's team and by slot. The writer's thread keeps them, and the window takes them at the
/// run's `Complete`.
#[derive(Debug, Default)]
pub(crate) struct WrittenMenus(Mutex<BTreeMap<ExportId, BTreeMap<KitSlot, KitMenu>>>);

impl WrittenMenus {
    /// The record of `export_id`'s team was written holding `menus`.
    pub(crate) fn keep(&self, export_id: ExportId, menus: BTreeMap<KitSlot, KitMenu>) {
        self.0.lock().unwrap().insert(export_id, menus);
    }

    /// Everything kept so far, which leaves nothing kept.
    pub(crate) fn take(&self) -> BTreeMap<ExportId, BTreeMap<KitSlot, KitMenu>> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}
