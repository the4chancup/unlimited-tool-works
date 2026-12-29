//! The arguments row: the save its field holds, the room the field and the exports path take,
//! and the exports folder the setting names.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use egui::accesskit;
use pes_version::PesVersion;
use studio_core::{ActionEffect, PipelineEvent, ShellRequest, StudioTool};

use super::{
    Window, at_export, button, centre, clean_old_export, draw_empty, game_save, labeled,
    old_export, open, painted, read_to_end, read_with_a_save, save_field, scripted_run,
    set_modified, tick_until_done, tooltip_shows, type_into_save, upgrade_to_end, written,
};
use crate::messages::INPUT;

// The scenario's Save half:
// EU-GUI-01
#[test]
fn the_save_field_holds_the_discovered_save_and_upgrade_is_enabled() {
    let mut w = open("view_save_found", PesVersion::Pes21);
    old_export(&w, "co Spring");
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    let nodes = draw_empty(&mut w);
    assert_eq!(
        save_field(&nodes).value(),
        Some(save.display().to_string().as_str()),
        "the field holds the discovered save's path"
    );
    labeled(&nodes, "Save");
    assert!(
        button(&nodes, "Upgrade").is_disabled(),
        "the read is in flight on the first frame"
    );
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    assert!(
        !button(&nodes, "Upgrade").is_disabled(),
        "the read left the export ready"
    );
}

// The scenario's Save half:
// EU-GUI-01
#[test]
fn with_no_save_the_field_is_empty_until_text_is_typed() {
    let mut w = open("view_save_none", PesVersion::Pes21);
    old_export(&w, "co Spring");
    let nodes = draw_empty(&mut w);
    assert!(
        save_field(&nodes).value().unwrap_or_default().is_empty(),
        "no save found leaves the field empty"
    );
    assert!(button(&nodes, "Upgrade").is_disabled());
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    let nodes = type_into_save(&mut w, &save.display().to_string());
    assert_eq!(
        save_field(&nodes).value(),
        Some(save.display().to_string().as_str())
    );
    assert!(
        button(&nodes, "Upgrade").is_disabled(),
        "the read the typed save started is in flight"
    );
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    assert!(
        !button(&nodes, "Upgrade").is_disabled(),
        "the read left the export ready"
    );
}

// The Save field takes the row's free width, the draft's `flex: 1` with a
// 120-point floor.
#[test]
fn the_save_field_takes_the_row_s_free_width() {
    let mut w = open("view_field_width", PesVersion::Pes21);
    // A short absolute path: the test folder's own path, under a mutation run's
    // copy of the tree, is long enough to leave the field at its floor.
    let short = w.root.ancestors().last().unwrap().join("exports");
    w.settings.lock().unwrap().common.exports_folder_path = short.clone();
    let mut right_edge = 0.0f32;
    let nodes = w
        .window
        .frame(Vec::new(), |ui| {
            right_edge = ui.max_rect().right();
            w.tool.view(ui, &w.ctx)
        })
        .1;
    let path_text = short.display().to_string();
    let path = nodes
        .iter()
        .find(|node| node.value() == Some(path_text.as_str()))
        .expect("the exports path label");
    let bounds = path.bounds().expect("a widget has bounds");
    let toggle = |name: &str| button(&nodes, name).bounds().expect("drawn");
    let ends = toggle("Grid").x1 as f32;
    assert!(
        (ends - right_edge).abs() <= 1.0,
        "the toggle's right edge {ends} is the row's {right_edge}"
    );
    // The space from the end of `into` to the path is the row's own when the field took
    // the free width; the bound below only keeps this case off the field's floor.
    let into = labeled(&nodes, "into").bounds().expect("drawn").x1;
    let gap = bounds.x0 - into;
    let spacing = f64::from(w.window.ctx.global_style().spacing.item_spacing.x);
    assert!((gap - spacing).abs() <= 1.0, "{gap}, not {spacing}");
    assert!((toggle("Files").x0 - bounds.x1 - 16.0).abs() <= 1.0);
    let field = save_field(&nodes).bounds().expect("a widget has bounds");
    assert!(
        field.x1 - field.x0 > 140.0,
        "the field is wider than the 120-point floor: {field:?}"
    );
    // Between the field and `into`: Browse, then the switch.
    let left = |label: &str| labeled(&nodes, label).bounds().expect("drawn").x0;
    let lefts = [
        left("Save"),
        field.x0,
        left("Browse…"),
        left("Upgrade without the save"),
        left("into"),
        bounds.x0,
        toggle("Files").x0,
        toggle("Grid").x0,
    ];
    assert!(lefts.is_sorted(), "the row's order: {lefts:?}");

    // Whatever width the path takes, the field leaves it whole.
    for length in 1..60 {
        let folder = short.with_file_name("d".repeat(length));
        w.settings.lock().unwrap().common.exports_folder_path = folder.clone();
        draw_empty(&mut w);
        assert!(!is_cut(&w, &folder.display().to_string()), "{length}");
    }
}

// A path too long for the row leaves the field at its floor and is cut where the toggle
// begins, whole in its tooltip.
#[test]
fn an_exports_path_too_long_for_the_row_is_cut_before_the_toggle() {
    let mut w = open("view_exports_path_cut", PesVersion::Pes21);
    let long = w.root.ancestors().last().unwrap().join("d".repeat(300));
    w.settings.lock().unwrap().common.exports_folder_path = long.clone();
    let nodes = draw_empty(&mut w);
    let field = save_field(&nodes).bounds().expect("a widget has bounds");
    assert!(
        (field.x1 - field.x0 - 120.0).abs() <= 1.0,
        "the field is the 120-point floor: {field:?}"
    );
    let long = long.display().to_string();
    assert!(is_cut(&w, &long));
    let path = labeled(&nodes, &long);
    let bounds = |node: &accesskit::Node| node.bounds().expect("drawn");
    let right = bounds(button(&nodes, "Grid")).x1;
    assert!((right - 1216.0).abs() <= 1.0, "the panel's margin: {right}");
    let room = bounds(button(&nodes, "Files")).x0 - 16.0 - bounds(path).x1;
    assert!((-1.0..=10.0).contains(&room), "less than a letter: {room}");
    let into = bounds(labeled(&nodes, "into")).x1;
    assert!(bounds(path).x0 > into, "after `into`, not under it");
    let at = centre(path);
    // The label itself is one node of that text, its tooltip the other.
    assert!(tooltip_shows(&mut w, at, |text| text.starts_with("Each upgraded export")));
    let whole = draw_empty(&mut w);
    let named = |node: &&accesskit::Node| node.value() == Some(long.as_str());
    assert_eq!(
        whole.iter().filter(named).count(),
        2,
        "the whole path on hover"
    );
}

/// Whether `text`, painted this frame, is cut short.
fn is_cut(w: &Window, text: &str) -> bool {
    let cut = w
        .window
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => Some(shape.galley.elided),
            _ => None,
        });
    cut.unwrap_or_else(|| panic!("no text run of {text:?}"))
}

// The discovery runs once per version and never over an edit.
#[test]
fn discovery_runs_once_per_version_and_never_over_an_edit() {
    let mut w = open("view_discovery", PesVersion::Pes21);
    // Two PES 21 saves, the 222... one an hour newer: discovery takes the
    // newest. The newer one's time is set, as discovery's own tests set theirs:
    // two quick writes can share a timestamp.
    let older = game_save(&w.documents, PesVersion::Pes21, Some("111111111111111111"));
    let newer = game_save(&w.documents, PesVersion::Pes21, Some("222222222222222222"));
    let base = older.metadata().unwrap().modified().unwrap();
    set_modified(&newer, base + Duration::from_secs(3600));
    let nodes = draw_empty(&mut w);
    assert_eq!(
        save_field(&nodes).value(),
        Some(newer.display().to_string().as_str()),
        "the field holds the newest save found"
    );
    assert!(
        button(&nodes, "Upgrade").is_disabled(),
        "a save found but no export listed keeps Upgrade disabled"
    );
    // A newer save under Documents does not move the field: discovery ran once.
    let later = game_save(&w.documents, PesVersion::Pes21, Some("333333333333333333"));
    set_modified(&later, base + Duration::from_secs(7200));
    let nodes = draw_empty(&mut w);
    assert_eq!(
        save_field(&nodes).value(),
        Some(newer.display().to_string().as_str()),
        "the field keeps the save discovery first found"
    );
    // A version with no save leaves the field empty.
    w.settings.lock().unwrap().common.pes_version = PesVersion::Pes19;
    let nodes = draw_empty(&mut w);
    assert!(
        save_field(&nodes).value().unwrap_or_default().is_empty(),
        "no PES 19 save leaves the field empty"
    );
    // A version switch runs discovery for the new version.
    w.settings.lock().unwrap().common.pes_version = PesVersion::Pes20;
    let pes20 = game_save(&w.documents, PesVersion::Pes20, Some("333333333333333333"));
    let nodes = draw_empty(&mut w);
    assert_eq!(
        save_field(&nodes).value(),
        Some(pes20.display().to_string().as_str()),
        "the field holds the PES 20 save"
    );
    // An edit stands: switching back does not overwrite it.
    let nodes = type_into_save(&mut w, "edited");
    let edited = save_field(&nodes).value().unwrap().to_owned();
    w.settings.lock().unwrap().common.pes_version = PesVersion::Pes21;
    let nodes = draw_empty(&mut w);
    assert_eq!(
        save_field(&nodes).value(),
        Some(edited.as_str()),
        "the member's edit stays"
    );
}

// The exports folder is the setting's, never a fixed `exports`.
#[test]
fn the_exports_folder_follows_the_setting() {
    let mut w = open("view_exports_folder", PesVersion::Pes21);
    w.settings.lock().unwrap().common.exports_folder_path = PathBuf::from("cup exports");
    old_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    let into = w.root.join("cup exports").display().to_string();
    assert!(
        painted(&w).iter().any(|text| text == &into),
        "the `into` path is the configured exports folder"
    );
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    // The run wrote the one upgraded export's folder under `cup exports`,
    // and no `exports` folder exists beside the app.
    let entries = fs::read_dir(w.root.join("cup exports"))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(
        entries.len(),
        1,
        "`cup exports` holds the one upgraded export's folder"
    );
    assert!(
        entries[0].path().is_dir(),
        "the upgraded export's folder is a folder"
    );
    assert!(
        !w.root.join("exports").exists(),
        "no `exports` folder: the setting names `cup exports`"
    );
    let ShellRequest::Notify(notice) = w.requests.try_recv().unwrap() else {
        panic!("the run's end sends a notice")
    };
    let action = notice.action.expect("the notice carries its action");
    assert_eq!(
        action.effect,
        ActionEffect::OpenFolder(w.root.join("cup exports")),
        "the action opens the configured exports folder"
    );
}

#[test]
fn a_run_shows_and_opens_the_folder_it_writes_into_when_the_setting_changes_meanwhile() {
    let mut w = open("view_exports_folder_changed", PesVersion::Pes21);
    let set_folder = |w: &Window, folder: &str| {
        w.settings.lock().unwrap().common.exports_folder_path = PathBuf::from(folder);
    };
    let shows = |w: &Window, folder: &str| {
        let into = w.root.join(folder).display().to_string();
        painted(w).contains(&into)
    };
    set_folder(&w, "cup exports");
    clean_old_export(&w, "co Spring");
    read_with_a_save(&mut w);
    let processed = PipelineEvent::ExportProcessed { export_id: INPUT };
    let ends = vec![at_export(0, processed), at_export(0, written())];
    let (release, _cancel) = scripted_run(&mut w, &["co Spring"], Vec::new(), ends);

    set_folder(&w, "other exports");
    draw_empty(&mut w);
    assert!(shows(&w, "cup exports"), "the `into` path during the run");
    assert!(!shows(&w, "other exports"), "and no other");
    release.send(()).unwrap();
    tick_until_done(&mut w);
    let ShellRequest::Notify(notice) = w.requests.try_recv().unwrap() else {
        panic!("the run's end sends a notice")
    };
    let action = notice.action.expect("the notice carries its action");
    assert_eq!(
        action.effect,
        ActionEffect::OpenFolder(w.root.join("cup exports"))
    );
    draw_empty(&mut w);
    assert!(
        shows(&w, "other exports"),
        "the setting's, once it has ended"
    );
}
