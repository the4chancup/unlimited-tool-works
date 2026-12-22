//! A run's outcomes through the steps of the check its end starts.

use super::*;

/// Sends the run's end and ticks until `tool` has seen it, which starts the check after it.
fn end_run_alone(tool: &mut Tool, ctx: &ToolContext, release: &crossbeam_channel::Sender<()>) {
    release.send(()).unwrap();
    poll_until_done(|| {
        tool.tick(ctx);
        tool.run_log.is_running()
    });
}

// TC-GUI-12
#[test]
fn an_export_copied_in_after_the_last_check_shows_its_outcomes_at_the_step_that_reads_it() {
    let (temp, ctx, mut tool, release) = compiling("run_cells_steps_copied_in", |_| {});
    let root = temp.path();
    let (folder, archive) = ("a Midcup Grid", "egg Midcup Cup.7z");
    fs::remove_dir_all(root.join("exports/egg Midcup Tracer")).unwrap();
    ringless_export(root, folder, &["01 - A"]);
    add_archive(root, "egg Midcup Tracer.7z", archive);
    let mut events = Vec::new();
    for (id, export, player) in [
        (1, folder, "Players/01 - A"),
        (2, archive, "Players/05 - The Chad Stormworks Player"),
    ] {
        events.extend([
            started(id, export),
            status(id, player, FolderStatus::Processing),
            status(id, player, FolderStatus::Done),
            processed(id),
        ]);
    }
    events.push(written(3));
    tool.run_log.append_test_events(events);
    tool.tick(&ctx);
    let before = tool.live_check.rows_version();
    end_run_alone(&mut tool, &ctx, &release);

    // The first step, the shallow check's, then /co/'s and /a/'s in either order.
    steps_up_to(&mut tool, &ctx, before + 4);
    let done = (CellState::Done, None);
    let shown = look(player(keyed(tool.rows(), folder), 1).unwrap());
    assert_eq!(shown, done, "the folder's");
    let read = deep_checked(keyed(tool.live_check.rows(), archive));
    assert!(!read, "premise: not read");
    next_step(&mut tool, &ctx);
    let shown = look(player(keyed(tool.rows(), archive), 5).unwrap());
    assert_eq!(shown, done, "the archive's");
    finish_check(&mut tool, &ctx);
    let shown = look(player(keyed(tool.rows(), archive), 5).unwrap());
    assert_eq!(shown, done, "once the check has ended");
}

// TC-GUI-12
#[test]
fn a_label_s_finding_and_the_portraits_outcome_stay_through_the_steps() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_steps_kept", |root| {
        let portrait = "Players/05 - The Chad Stormworks Player/portrait.dds";
        let portrait = fs::read(tracer().join(portrait)).unwrap();
        add_file(root, "co Midcup Map/Portraits/03.dds", &portrait);
    });
    let export_id = ExportId(1);
    tool.run_log.append_test_events([
        started(1, "co Midcup Map"),
        status(1, "Portraits/03.dds", FolderStatus::Processing),
        status(1, "Portraits/03.dds", FolderStatus::Done),
        finding("pack_failed", Severity::Error, Scope::Export { export_id }),
        written(3),
    ]);
    tool.tick(&ctx);
    let shown = |tool: &mut Tool, when: &str| {
        let team = row(tool.rows(), "/co/");
        let portraits = portraits(team).unwrap();
        assert_eq!(look(portraits), (CellState::Done, None), "{when}");
        assert!(team.label.run_ring, "{when}: the label's ring");
        let failed = |message: &&Message| message.code.code == "pack_failed";
        let messages = team.label.messages.iter().filter(failed).count();
        assert_eq!(messages, 1, "{when}: the label's message");
    };
    shown(&mut tool, "premise: during the run");
    let before = tool.live_check.rows_version();
    end_run_alone(&mut tool, &ctx, &release);

    // The first step, then /co/'s and /egg/'s.
    for step in 1..=3 {
        steps_up_to(&mut tool, &ctx, before + step);
        shown(&mut tool, &format!("step {step}"));
    }
    let placed = tool.run_log.run_cells().version();
    finish_check(&mut tool, &ctx);
    shown(&mut tool, "once the check has ended");
    let after = tool.run_log.run_cells().version();
    assert_eq!(after, placed, "the ticks after the last step place nothing");

    tool.start_check(&ctx, Reach::Every);
    finish_check(&mut tool, &ctx);
    shown(&mut tool, "after a later check");
    let after = tool.run_log.run_cells().version();
    assert_eq!(after, placed, "the later check finds no event to place");
}
