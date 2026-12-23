//! What a run's tasks leave on the cells and the team label once they end.

use std::collections::BTreeMap;

use kit_config::KitSlot;

use super::super::grid::codes;
use super::*;
use crate::bins::KitMenu;
use crate::check::live::rows::{self, KIT_COLUMNS};
use crate::row_actions::RowAction;
use crate::view::toolbar::summary;

// TC-GUI-12
#[test]
fn a_cell_keeps_its_check_state_while_its_task_is_in_flight_and_shows_done_when_it_ends() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_one_task", |_| {});
    let place = {
        let rows = tool.rows();
        player(row(rows, "/co/"), 1).unwrap().place.clone()
    };
    tool.run_log.append_test_events([
        started(1, "co Midcup Map"),
        status(1, &place, FolderStatus::Processing),
    ]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            (CellState::FullOk, None),
            "a task in flight keeps the check's look"
        );
    }
    tool.run_log
        .append_test_events([status(1, &place, FolderStatus::Done)]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            (CellState::Done, None)
        );
    }
    end_run(&mut tool, &ctx, release);
}

// TC-GUI-12
#[test]
fn a_cell_s_check_ring_raises_its_outcome() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_ring", |root| {
        add_kit(root, "co Midcup Map", "p1 - Home");
        add_file(root, "co Midcup Map/Kits/p1 - Home/icon_99", b"");
    });
    let (player_place, kit_place) = {
        let rows = tool.rows();
        let team = row(rows, "/co/");
        (
            player(team, 7).unwrap().place.clone(),
            kit(team, 1).unwrap().place.clone(),
        )
    };
    {
        let rows = tool.rows();
        let team = row(rows, "/co/");
        assert_eq!(player(team, 7).unwrap().outline, Some(Outline::Error));
        assert_eq!(kit(team, 1).unwrap().outline, Some(Outline::Warning));
    }
    tool.run_log.append_test_events([
        started(1, "co Midcup Map"),
        status(1, &player_place, FolderStatus::Processing),
        status(1, &player_place, FolderStatus::Done),
        status(1, &kit_place, FolderStatus::Processing),
        status(1, &kit_place, FolderStatus::Done),
    ]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        let team = row(rows, "/co/");
        assert_eq!(
            look(player(team, 7).unwrap()),
            (CellState::DoneWithErrors, None),
            "an Error ring raises Done to done with errors"
        );
        assert_eq!(
            look(kit(team, 1).unwrap()),
            (CellState::DoneWithWarnings, None),
            "a Warning ring raises Done to done with warnings"
        );
    }
    end_run(&mut tool, &ctx, release);
}

// TC-GUI-12
#[test]
fn a_cell_shows_the_worst_outcome_once_all_its_tasks_end() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_worst", |_| {});
    // A folder's tasks report its own path: its Models and Textures tasks alike.
    let folder = {
        let rows = tool.rows();
        player(row(rows, "/co/"), 1).unwrap().place.clone()
    };
    tool.run_log.append_test_events([
        started(1, "co Midcup Map"),
        status(1, &folder, FolderStatus::Processing),
        status(1, &folder, FolderStatus::Processing),
        status(1, &folder, FolderStatus::Processing),
    ]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            (CellState::FullOk, None),
            "tasks in flight keep the check's look"
        );
    }
    // Done, then done with errors, then done with warnings: the worst is neither the
    // first nor the latest.
    tool.run_log
        .append_test_events([status(1, &folder, FolderStatus::Done)]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            (CellState::FullOk, None),
            "two tasks still in flight keep the check's look"
        );
    }
    tool.run_log.append_test_events([
        status(1, &folder, FolderStatus::DoneWithErrors),
        status(1, &folder, FolderStatus::DoneWithWarning),
    ]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            (CellState::DoneWithErrors, None),
            "the worst ended outcome shows"
        );
    }
    // A task in flight again shows the check's look; its Done brings the worst back.
    tool.run_log
        .append_test_events([status(1, &folder, FolderStatus::Processing)]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            (CellState::FullOk, None),
            "a task in flight shows the check's look again"
        );
    }
    tool.run_log
        .append_test_events([status(1, &folder, FolderStatus::Done)]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            (CellState::DoneWithErrors, None),
            "the ended outcomes' worst stands once the new task ended"
        );
    }
    end_run(&mut tool, &ctx, release);
}

// TC-GUI-12
#[test]
fn a_failed_task_keeps_the_check_state_under_an_error_ring_and_a_portraits_task_shows_done() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_error", |root| {
        let portrait =
            fs::read(tracer().join("Players/05 - The Chad Stormworks Player/portrait.dds"))
                .unwrap();
        add_file(root, "co Midcup Map/Portraits/03.dds", &portrait);
        ringless_export(root, "a Midcup Grid", &["01 - A"]);
    });
    let (a_kit_place, a_kit_before, portraits_place) = {
        let rows = tool.rows();
        let a = row(rows, "/a/");
        assert!(
            ringless(a),
            "premise: /a/'s cells and label carry no check ring"
        );
        (
            kit(a, 0).unwrap().place.clone(),
            look(kit(a, 0).unwrap()),
            // A real portrait task names a file under `Portraits/`, not the folder.
            format!("{}/03.dds", portraits(row(rows, "/co/")).unwrap().place),
        )
    };
    tool.run_log.append_test_events([
        started(1, "co Midcup Map"),
        started(2, "a Midcup Grid"),
        status(2, &a_kit_place, FolderStatus::Processing),
        status(2, &a_kit_place, FolderStatus::Error),
        status(1, &portraits_place, FolderStatus::Processing),
        status(1, &portraits_place, FolderStatus::Done),
        processed(1),
        processed(2),
    ]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            look(kit(row(rows, "/a/"), 0).unwrap()),
            (a_kit_before.0, Some(Outline::Error)),
            "a failed task keeps the check's state under an Error ring"
        );
        assert_eq!(
            look(portraits(row(rows, "/co/")).unwrap()),
            (CellState::Done, None),
            "the portraits cell's task ended Done"
        );
        assert_eq!(
            label_look(row(rows, "/a/")),
            (CellState::DoneWithErrors, None),
            "the export's failed task makes its label done with errors"
        );
    }
    end_run(&mut tool, &ctx, release);
}

// TC-GUI-12
#[test]
fn the_label_shows_its_export_s_outcome_once_the_export_is_processed() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_label", |root| {
        // `/3/` (701) joins the list `compiling` wrote, so its export is not
        // blocked as a team the list lacks.
        write_teams_list(root, "792\t/egg/\n701\t/3/\n");
        ringless_export(root, "a Midcup Grid", &["01 - A", "03 - B"]);
        ringless_export(root, "3 Midcup Grid", &["01 - A"]);
    });
    // `/a/`'s cells end done, done with errors, done in drawing order, the worst
    // neither first nor last; `/3/`'s all end done; `/co/` is processed with no
    // task outcome, and `/egg/` (the sandbox's own) gets no event.
    let (a_places, three_places, before) = {
        let rows = tool.rows();
        let a = row(rows, "/a/");
        let three = row(rows, "/3/");
        for team in [a, three] {
            assert!(
                ringless(team),
                "premise: the row's cells and label carry no check ring"
            );
        }
        (
            [
                player(a, 1).unwrap().place.clone(),
                player(a, 3).unwrap().place.clone(),
                kit(a, 0).unwrap().place.clone(),
            ],
            [
                player(three, 1).unwrap().place.clone(),
                kit(three, 0).unwrap().place.clone(),
            ],
            ["/co/", "/a/", "/3/", "/egg/"].map(|name| label_look(row(rows, name))),
        )
    };
    let mut events = vec![
        started(1, "co Midcup Map"),
        started(2, "a Midcup Grid"),
        started(3, "3 Midcup Grid"),
    ];
    for (place, outcome) in a_places.iter().zip([
        FolderStatus::Done,
        FolderStatus::DoneWithErrors,
        FolderStatus::Done,
    ]) {
        events.push(status(2, place, FolderStatus::Processing));
        events.push(status(2, place, outcome));
    }
    for place in &three_places {
        events.push(status(3, place, FolderStatus::Processing));
        events.push(status(3, place, FolderStatus::Done));
    }
    tool.run_log.append_test_events(events);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            ["/co/", "/a/", "/3/", "/egg/"].map(|name| label_look(row(rows, name))),
            before,
            "before ExportProcessed a label is unchanged, and so is the label of a row no \
             task reached"
        );
    }
    tool.run_log
        .append_test_events([processed(1), processed(2), processed(3)]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            label_look(row(rows, "/co/")),
            before[0],
            "/co/ was processed with no task outcome: its label is kept"
        );
        assert_eq!(
            label_look(row(rows, "/a/")),
            (CellState::DoneWithErrors, None),
            "a cell ending done with errors between cells ending done makes its label so"
        );
        assert_eq!(
            label_look(row(rows, "/3/")),
            (CellState::Done, None),
            "cells all ending done make their label done"
        );
        assert_eq!(
            label_look(row(rows, "/egg/")),
            before[3],
            "a row the run never reached keeps its label"
        );
    }
    end_run(&mut tool, &ctx, release);
}

// TC-GUI-12
#[test]
fn the_outcomes_stay_through_the_check_the_run_s_end_starts_until_the_next_compile() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_outcomes_stay", |root| {
        install_pes(root);
        ringless_export(root, "a Midcup Grid", &["09 - A"]);
    });
    let (place, check_look, dropped) = {
        let rows = tool.rows();
        let cell = player(row(rows, "/co/"), 1).unwrap();
        let dropped = player(row(rows, "/co/"), 3).unwrap();
        assert_eq!(dropped.outline, None, "premise: the check gave 03 no ring");
        (cell.place.clone(), look(cell), dropped.place.clone())
    };
    // 03's task fails and drops its folder: the run leaves it in its check colour with an
    // Error ring. /a/'s only event is an export-scoped Error finding, which rings its label.
    tool.run_log.append_test_events([
        started(1, "co Midcup Map"),
        started(2, "a Midcup Grid"),
        status(1, &place, FolderStatus::Processing),
        status(1, &place, FolderStatus::Done),
        status(1, &dropped, FolderStatus::Processing),
        status(1, &dropped, FolderStatus::Error),
        finding(
            "pack_failed",
            Severity::Error,
            Scope::Export {
                export_id: ExportId(2),
            },
        ),
        written(3),
    ]);
    tool.tick(&ctx);
    release.send(()).unwrap();
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    assert!(
        tool.live_check.is_running(),
        "premise: the run's end started a check, which no tick has polled yet"
    );
    let mut window = Headless::new();
    let visuals = window.ctx.style_of(window.ctx.theme()).visuals.clone();
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert_eq!(
        painted_fill(&window, cell_rect(&nodes, "01")),
        studio_core::theme::palette(&visuals).grid_done,
        "the outcome is painted while that check runs"
    );
    let dropped_rect = cell_rect(&nodes, "03");
    assert!(
        window.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Rect(rect)
                if rect.rect == dropped_rect && rect.stroke.color == visuals.error_fg_color
        )),
        "the dropped folder's Error ring is painted while that check runs"
    );
    let label_rect = cell_rect(&nodes, "/a/");
    assert!(
        window.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Rect(rect)
                if rect.rect == label_rect && rect.stroke.color == visuals.error_fg_color
        )),
        "the export-scoped finding's Error ring is painted on its label while that check runs"
    );
    finish_check(&mut tool, &ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            (CellState::Done, None),
            "the outcomes outlive the check the run's end starts"
        );
    }
    // A later check, as a changed setting starts, finds none of the run's events left.
    tool.live_check.start(&ctx, Reach::Every);
    finish_check(&mut tool, &ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            (CellState::Done, None),
            "the outcomes outlive a later check too"
        );
    }
    tool.run_log.start_compile(
        &ctx,
        crate::cli::Mode::Normal,
        &[],
        Vec::new,
        &Arc::default(),
    );
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            check_look,
            "the next compile's start clears them before any tick"
        );
    }
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    finish_check(&mut tool, &ctx);
}

/// Where the menu icon of a kit's cell comes from once a run has ended.
#[derive(Clone, Copy)]
enum Icon {
    Check,
    Run,
    Nowhere,
}

/// /co/'s kits, a column each, GK first: whether the kit's `colors.txt` is there, how its task
/// in the run ended, if it had one, whether the bin the run wrote holds the kit, and the icon its
/// cell then shows.
const KITS: [(bool, Option<FolderStatus>, bool, Icon); 10] = [
    (true, Some(FolderStatus::Done), true, Icon::Check),
    (true, Some(FolderStatus::Error), true, Icon::Run),
    (true, Some(FolderStatus::Error), false, Icon::Nowhere),
    (true, None, true, Icon::Check),
    (false, Some(FolderStatus::Done), true, Icon::Run),
    (false, Some(FolderStatus::DoneWithWarning), true, Icon::Run),
    (false, Some(FolderStatus::DoneWithErrors), true, Icon::Run),
    (false, Some(FolderStatus::Done), false, Icon::Nowhere),
    (false, Some(FolderStatus::Error), true, Icon::Run),
    (false, None, true, Icon::Nowhere),
];

/// The menu icon the run of the kits' tests writes for the kit at `column`, unlike any other's.
fn run_menu(column: usize) -> KitMenu {
    let shade = column as u8;
    KitMenu {
        colors: [[shade, 1, 2], [3, 4, shade]],
        icon: shade,
    }
}

/// The menu icons of /co/'s kit cells, GK first, then that of /a/'s K1.
fn kit_icons(tool: &mut Tool) -> Vec<Option<KitIcon>> {
    let rows = tool.rows();
    let co = (0..KITS.len()).map(|column| kit(row(rows, "/co/"), column));
    co.chain([kit(row(rows, "/a/"), 1)])
        .map(|cell| cell.unwrap().kit_icon)
        .collect()
}

/// A run in flight over /co/'s `KITS` and /a/'s p1, which lists no colours, its tasks ended and
/// its menus left for its `Complete`, still to come; then the icons the check gives.
fn kits_run(
    test: &str,
) -> (
    ScratchFolder,
    ToolContext,
    Tool,
    crossbeam_channel::Sender<()>,
    Vec<Option<KitIcon>>,
) {
    let folder = |column: usize| match column {
        0 => "g1".to_owned(),
        column => format!("p{column}"),
    };
    let (temp, ctx, mut tool, release) = compiling(test, |root| {
        install_pes(root);
        ringless_export(root, "a Midcup Grid", &["09 - A"]);
        add_kit(root, "a Midcup Grid", "p1");
        let exports = root.join("exports");
        fs::remove_file(exports.join("a Midcup Grid/Kits/p1/colors.txt")).unwrap();
        for (column, (listed, ..)) in KITS.into_iter().enumerate() {
            let kit = folder(column);
            add_kit(root, "co Midcup Map", &kit);
            if !listed {
                let kits = exports.join("co Midcup Map/Kits");
                fs::remove_file(kits.join(kit).join("colors.txt")).unwrap();
            }
        }
    });
    let checked = kit_icons(&mut tool);
    let listed = KITS.map(|(listed, ..)| listed.then(tracer_icon));
    assert_eq!(checked[..KITS.len()], listed, "premise");
    assert_eq!(checked[KITS.len()], None, "premise: /a/'s");

    let mut events = vec![started(1, "co Midcup Map"), started(2, "a Midcup Grid")];
    let mut ended = |export, kit: &str, outcome| {
        let path = format!("Kits/{kit}");
        events.push(status(export, &path, FolderStatus::Processing));
        events.push(status(export, &path, outcome));
    };
    let mut menus = BTreeMap::new();
    for (column, (_, outcome, holds, _)) in KITS.into_iter().enumerate() {
        if let Some(outcome) = outcome {
            ended(1, &folder(column), outcome);
        }
        if holds {
            menus.insert(KIT_COLUMNS[column].0, run_menu(column));
        }
    }
    ended(2, "p1", FolderStatus::Done);
    tool.run_log.append_test_events(events);
    tool.tick(&ctx);
    let written = tool.run_log.written_menus();
    written.keep(ExportId(1), menus);
    let a_menus = BTreeMap::from([(KitSlot::P1, run_menu(KITS.len()))]);
    written.keep(ExportId(2), a_menus);
    (temp, ctx, tool, release, checked)
}

// TC-GUI-10
#[test]
fn a_kit_s_cell_shows_its_run_s_menu_icon_from_the_run_s_complete_to_the_next_compile() {
    let (_temp, ctx, mut tool, release, checked) = kits_run("run_cells_kit_icons");
    let run_icon = |column| Some(rows::kit_icon(&run_menu(column)));
    let mut expected: Vec<Option<KitIcon>> = KITS
        .into_iter()
        .enumerate()
        .map(|(column, (.., shown))| match shown {
            Icon::Check => checked[column],
            Icon::Run => run_icon(column),
            Icon::Nowhere => None,
        })
        .collect();
    expected.push(run_icon(KITS.len()));
    assert_eq!(kit_icons(&mut tool), checked, "nothing is written yet");

    // The last event, so only `Complete` itself can have the rows built again.
    tool.run_log.append_test_events([written(3)]);
    tool.tick(&ctx);
    assert_eq!(kit_icons(&mut tool), expected, "at the run's Complete");
    end_run(&mut tool, &ctx, release);
    assert_eq!(kit_icons(&mut tool), expected, "after the check at its end");
    tool.start_check(&ctx, Reach::Every);
    finish_check(&mut tool, &ctx);
    assert_eq!(kit_icons(&mut tool), expected, "after a later check");

    let mode = crate::cli::Mode::Normal;
    tool.run_log
        .start_compile(&ctx, mode, &[], Vec::new, &Arc::default());
    assert_eq!(kit_icons(&mut tool), checked, "the next compile's start");
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    finish_check(&mut tool, &ctx);
}

// TC-GUI-10
#[test]
fn a_run_that_wrote_nothing_leaves_every_kit_s_menu_icon_the_check_s() {
    let (_temp, ctx, mut tool, release, checked) = kits_run("run_cells_kit_icons_unwritten");
    tool.run_log.append_test_events([written(0)]);
    tool.tick(&ctx);
    assert_eq!(kit_icons(&mut tool), checked, "at the run's Complete");
    end_run(&mut tool, &ctx, release);
    assert_eq!(kit_icons(&mut tool), checked, "after the run");
}

// TC-GUI-13
#[test]
fn a_run_that_wrote_nothing_leaves_every_cell_at_its_check_state() {
    for (index, files) in [Some(0), None].into_iter().enumerate() {
        let (_temp, ctx, mut tool, release) =
            compiling(&format!("run_cells_wrote_nothing_{index}"), |_| {});
        let (place, checks) = {
            let rows = tool.rows();
            let team = row(rows, "/co/");
            (
                player(team, 1).unwrap().place.clone(),
                [
                    look(player(team, 1).unwrap()),
                    look(player(team, 7).unwrap()),
                    look(kit(team, 0).unwrap()),
                    label_look(team),
                ],
            )
        };
        let mut events = vec![
            started(1, "co Midcup Map"),
            status(1, &place, FolderStatus::Processing),
            status(1, &place, FolderStatus::Done),
            processed(1),
        ];
        if let Some(files) = files {
            events.push(written(files));
        }
        tool.run_log.append_test_events(events);
        tool.tick(&ctx);
        {
            let rows = tool.rows();
            assert_eq!(
                look(player(row(rows, "/co/"), 1).unwrap()),
                (CellState::Done, None),
                "files {files:?}: the outcome showed while the run was in flight"
            );
        }
        end_run(&mut tool, &ctx, release);
        {
            let rows = tool.rows();
            let team = row(rows, "/co/");
            assert_eq!(
                [
                    look(player(team, 1).unwrap()),
                    look(player(team, 7).unwrap()),
                    look(kit(team, 0).unwrap()),
                    label_look(team),
                ],
                checks,
                "files {files:?}: a run that wrote nothing leaves no outcome"
            );
        }
    }
}

// TC-GUI-12
#[test]
fn an_id_note_and_a_run_s_outcome_are_both_drawn_whichever_came_first() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_notes", |root| {
        add_player(root, "a Midcup Grid", "01 - A");
        add_kit(root, "a Midcup Grid", "g1");
        complete(&root.join("exports/a Midcup Grid"), PesVersion::Pes21, &[]);
    });
    let in_use = || Note::InUse {
        id: TeamId::new(702).unwrap(),
        holder: TeamName::new("a").unwrap(),
    };
    let (co_place, a_place) = {
        let rows = tool.rows();
        (
            player(row(rows, "/co/"), 1).unwrap().place.clone(),
            player(row(rows, "/a/"), 1).unwrap().place.clone(),
        )
    };
    // The note first, the outcomes second: /co/'s own cell and /a/'s.
    tool.id_notes.set("co Midcup Map", Some(in_use()));
    tool.run_log.append_test_events([
        started(1, "co Midcup Map"),
        status(1, &co_place, FolderStatus::Processing),
        status(1, &co_place, FolderStatus::Done),
        started(2, "a Midcup Grid"),
        status(2, &a_place, FolderStatus::Processing),
        status(2, &a_place, FolderStatus::Done),
    ]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert!(
            matches!(row(rows, "/co/").body, RowBody::Messages(_)),
            "the note's question stands in place of the cells"
        );
        assert_eq!(
            look(player(row(rows, "/a/"), 1).unwrap()),
            (CellState::Done, None)
        );
    }
    // The note lifted, the noted row's own cell shows the outcome its run sent.
    tool.id_notes.set("co Midcup Map", None);
    {
        let rows = tool.rows();
        assert!(
            matches!(row(rows, "/co/").body, RowBody::Lines(_)),
            "the note taken away is drawn"
        );
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            (CellState::Done, None),
            "the noted row's own cell took the outcome"
        );
    }
    // Then the note again once the outcome is drawn, and lifted once more.
    tool.id_notes.set("co Midcup Map", Some(in_use()));
    {
        let rows = tool.rows();
        assert!(
            matches!(row(rows, "/co/").body, RowBody::Messages(_)),
            "a note entered after the outcomes is drawn"
        );
        assert_eq!(
            look(player(row(rows, "/a/"), 1).unwrap()),
            (CellState::Done, None),
            "the outcome stays"
        );
    }
    tool.id_notes.set("co Midcup Map", None);
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            (CellState::Done, None),
            "the outcome outlives the note either way round"
        );
    }
    end_run(&mut tool, &ctx, release);
}

// TC-GUI-12
#[test]
fn the_label_s_own_task_ends_done_with_warnings() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_label_task", |root| {
        ringless_export(root, "a Midcup Grid", &["01 - A"]);
    });
    // `/a/`'s cells all end done; its logo task — the path `TaskKind::Logo` names,
    // which `target` places on the label — ends done with warnings.
    let a_places = {
        let rows = tool.rows();
        let a = row(rows, "/a/");
        [
            player(a, 1).unwrap().place.clone(),
            kit(a, 0).unwrap().place.clone(),
        ]
    };
    let mut events = vec![started(2, "a Midcup Grid")];
    for place in &a_places {
        events.push(status(2, place, FolderStatus::Processing));
        events.push(status(2, place, FolderStatus::Done));
    }
    events.push(status(2, "logo.png", FolderStatus::Processing));
    events.push(status(2, "logo.png", FolderStatus::DoneWithWarning));
    events.push(processed(2));
    tool.run_log.append_test_events(events);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            label_look(row(rows, "/a/")),
            (CellState::DoneWithWarnings, None),
            "the label's own task ending done with warnings makes its label so"
        );
    }
    end_run(&mut tool, &ctx, release);
}

// TC-GUI-12
#[test]
fn a_done_cell_is_painted_in_the_done_fill() {
    let (_temp, ctx, mut tool, release, place) = in_flight("run_cells_painted");
    tool.run_log
        .append_test_events([status(1, &place, FolderStatus::Done)]);
    tool.tick(&ctx);
    let mut window = Headless::new();
    let visuals = window.ctx.style_of(window.ctx.theme()).visuals.clone();
    let done_fill = studio_core::theme::palette(&visuals).grid_done;
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert_eq!(
        painted_fill(&window, cell_rect(&nodes, "01")),
        done_fill,
        "the cell the run ended done is painted in the done fill, not the check's"
    );
    end_run(&mut tool, &ctx, release);
}

// A referee past the 23rd is drawn on the export's second line, and his task's outcome
// reaches that cell.
// TC-GUI-12
#[test]
fn a_referee_on_the_second_line_shows_his_task_s_outcome() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_referee_line", |root| {
        add_file(root, "refs Cup/players.txt", b"01 A\n35 B\n");
        add_player(root, "refs Cup", "A");
        add_player(root, "refs Cup", "B");
    });
    let place = {
        let rows = tool.rows();
        player(row(rows, "/refs/"), 35).unwrap().place.clone()
    };
    tool.run_log.append_test_events([
        started(2, "refs Cup"),
        status(2, &place, FolderStatus::Processing),
        status(2, &place, FolderStatus::Done),
    ]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        let referees = row(rows, "/refs/");
        assert_eq!(
            look(player(referees, 35).unwrap()),
            (CellState::Done, None),
            "the second line's cell takes its task's outcome"
        );
    }
    end_run(&mut tool, &ctx, release);
}

// TC-GUI-12
#[test]
fn a_cell_ringed_with_no_task_outcome_raises_its_label() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_ring_no_outcome", |_| {});
    let place = {
        let rows = tool.rows();
        let team = row(rows, "/co/");
        assert_eq!(
            label_look(team).1,
            None,
            "premise: /co/'s label carries no ring"
        );
        assert_eq!(
            look(player(team, 7).unwrap()).1,
            Some(Outline::Error),
            "premise: player 07's cell carries the check's Error ring"
        );
        player(team, 1).unwrap().place.clone()
    };
    // The run reaches 01 alone: his task ends done, the export is processed, and 07's
    // ringed cell saw no task of the run's.
    tool.run_log.append_test_events([
        started(1, "co Midcup Map"),
        status(1, &place, FolderStatus::Processing),
        status(1, &place, FolderStatus::Done),
        processed(1),
    ]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            label_look(row(rows, "/co/")),
            (CellState::DoneWithErrors, None),
            "a cell ringed with no task outcome raises its label"
        );
    }
    end_run(&mut tool, &ctx, release);
}

// TC-GUI-41
#[test]
fn a_button_that_settles_a_row_clears_what_the_compile_said_of_it() {
    let clash = "duplicate_aesthetics_export";
    let set_aside = [
        ("a Midcup Off", "export_disabled"),
        ("co Midcup Map", clash),
        ("co Midcup Other", clash),
        ("refs Cup", "multiple_ref_exports"),
        ("refs Old", "multiple_ref_exports"),
    ];
    let (_temp, ctx, mut tool, release) = compiling("run_cells_settled", |root| {
        add_file(root, "a Midcup Off/NO_USE", b"");
        add_player(root, "co Midcup Other", "05 - E");
        for name in ["refs Cup", "refs Old"] {
            add_file(root, &format!("{name}/players.txt"), b"02 Keeper\n");
            add_player(root, name, "Keeper");
        }
    });
    for (id, (name, code)) in (1..).zip(set_aside) {
        tool.run_log
            .append_test_events([started(id, name), dropped(code, id), processed(id)]);
    }
    tool.run_log.append_test_events([written(1)]);
    end_run(&mut tool, &ctx, release);
    let holds = |tool: &mut Tool, name: &str, code: &str| {
        let team = tool.rows().iter().find(|row| row.key == name).unwrap();
        codes(&team.label).contains(&code)
    };
    for (name, code) in set_aside {
        assert!(holds(&mut tool, name, code), "premise: {name}, {code}");
    }

    for (clicked, action, settled, code) in [
        (
            "a Midcup Off",
            RowAction::Enable,
            "a Midcup Off",
            "export_disabled",
        ),
        (
            "co Midcup Map",
            RowAction::Disable,
            "co Midcup Other",
            clash,
        ),
        (
            "refs Cup",
            RowAction::Disable,
            "refs Old",
            "multiple_ref_exports",
        ),
    ] {
        tool.act_on_export(&ctx, clicked, action);
        finish_check(&mut tool, &ctx);
        assert!(!holds(&mut tool, settled, code), "{settled}, {code}");
    }
}

// The team of `3 Midcup Grid` is on no list, so the compile dropped the export. What the run
// said of it, before that finding or after, leaves its label and its cells as the check has
// them, and the row is clean once the team is listed and the file it named deleted.
// TC-GUI-12
#[test]
fn an_export_the_compile_dropped_keeps_the_check_s_row() {
    let unlisted = "3 Midcup Grid";
    let extra = "3 Midcup Grid/Players/03 - B/notes.exe";
    let (temp, ctx, mut tool, release) = compiling("run_cells_dropped", |root| {
        ringless_export(root, unlisted, &["03 - B"]);
        add_file(root, extra, b"");
    });
    let root = temp.path();
    let disallowed = || {
        finding(
            "file_type_disallowed",
            Severity::Error,
            Scope::Folder {
                export_id: ExportId(1),
                path: ScopePath::new("Players/03 - B").unwrap(),
            },
        )
    };
    let of = |rows: &[Row]| keyed(rows, unlisted).clone();
    let checked = of(tool.live_check.rows());
    assert_eq!(codes(&checked.label), ["team_name_unknown"], "premise");
    assert!(
        player(&checked, 3).is_some_and(|cell| !cell.messages.is_empty()),
        "premise: the check named the file too"
    );
    tool.run_log.append_test_events([
        started(1, unlisted),
        disallowed(),
        dropped("team_name_unknown", 1),
        disallowed(),
        processed(1),
        written(1),
    ]);
    tool.tick(&ctx);
    assert_eq!(of(tool.rows()), checked, "while the run goes");
    end_run(&mut tool, &ctx, release);

    write_teams_list(root, "792\t/egg/\n701\t/3/\n");
    fs::remove_file(root.join("exports").join(extra)).unwrap();
    tool.start_check(&ctx, Reach::Every);
    finish_check(&mut tool, &ctx);
    let settled = of(tool.rows());
    assert!(ringless(&settled), "{settled:?}");
    assert_eq!(settled.label.state, CellState::FullOk);
}

// Errors first sorts the rows with the run's outcomes on them: `/a/`, which the check found
// clean, goes over `/3/`, clean too and before it in the folder, once the run gives it an
// Error. `/co/`'s own Error is the check's.
#[test]
fn errors_first_lifts_an_export_whose_error_only_the_run_found() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_sorted", |root| {
        write_teams_list(root, "792\t/egg/\n701\t/3/\n");
        ringless_export(root, "3 Midcup Grid", &["01 - A"]);
        ringless_export(root, "a Midcup Grid", &["01 - A"]);
    });
    tool.detail.sort = crate::view::sort::Sort::ErrorsFirst;
    // /egg/ is the sandbox's own export, whose findings are not this test's.
    let order = |tool: &mut Tool| -> Vec<String> {
        tool.rows()
            .iter()
            .map(|row| row.label.text.clone())
            .filter(|label| label != "/egg/")
            .collect()
    };
    assert_eq!(
        order(&mut tool),
        ["/co/", "/3/", "/a/"],
        "premise: the check found an Error in /co/ alone"
    );
    tool.run_log.append_test_events([
        started(2, "a Midcup Grid"),
        finding(
            "pack_failed",
            Severity::Error,
            Scope::Export {
                export_id: ExportId(2),
            },
        ),
    ]);
    tool.tick(&ctx);
    // `/a/` and `/co/` both hold an Error, so they keep the folder's order.
    assert_eq!(order(&mut tool), ["/a/", "/co/", "/3/"]);
    end_run(&mut tool, &ctx, release);
}

// The run compiled `/co/`'s export. What the check after it drops is drawn as that check has
// it, whether its team got a second export or it was disabled, and takes its outcomes back once
// that is settled.
// TC-GUI-12
#[test]
fn an_export_a_later_check_drops_shows_that_check_s_row_until_it_is_settled() {
    let compiled = "co Midcup Map";
    let second = "co Midcup Map 2";
    let (temp, ctx, mut tool, release) = compiling("run_cells_later_drop", |_| {});
    let root = temp.path();
    let place = player(keyed(tool.rows(), compiled), 1)
        .unwrap()
        .place
        .clone();
    tool.run_log.append_test_events([
        started(1, compiled),
        status(1, &place, FolderStatus::Processing),
        status(1, &place, FolderStatus::Done),
        processed(1),
        written(1),
    ]);
    end_run(&mut tool, &ctx, release);
    let check = |tool: &mut Tool| {
        tool.start_check(&ctx, Reach::Every);
        finish_check(tool, &ctx);
    };
    let first = |tool: &mut Tool| look(player(keyed(tool.rows(), compiled), 1).unwrap());
    let skipped = |tool: &mut Tool| summary(tool.rows()).skipped;
    let before = skipped(&mut tool);
    assert_eq!(first(&mut tool), (CellState::Done, None), "premise");

    add_player(root, second, "05 - E");
    check(&mut tool);
    for name in [compiled, second] {
        let checked = keyed(tool.live_check.rows(), name).clone();
        assert!(codes(&checked.label).contains(&"duplicate_aesthetics_export"));
        assert_eq!(*keyed(tool.rows(), name), checked, "{name}");
    }
    assert_eq!(first(&mut tool), (CellState::Blocked, None));
    assert_eq!(skipped(&mut tool), before + 2, "both count as skipped");

    fs::remove_dir_all(root.join("exports").join(second)).unwrap();
    check(&mut tool);
    assert_eq!(first(&mut tool), (CellState::Done, None), "settled");

    add_file(root, &format!("{compiled}/NO_USE"), b"");
    check(&mut tool);
    let checked = keyed(tool.live_check.rows(), compiled).clone();
    assert!(checked.off, "premise: disabled");
    assert_eq!(*keyed(tool.rows(), compiled), checked, "disabled");
}
