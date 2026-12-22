//! The time a cell in flight is stamped with, which its light bar's sweep counts from.

use super::*;

#[test]
fn a_cell_in_flight_is_stamped_at_the_frames_time_once_and_forgets_it_at_done() {
    let (_temp, ctx, mut tool, release, place) = in_flight("run_cells_stamp");
    let mut window = Headless::new();
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let stamped = window.ctx.input(|input| input.time);
    {
        let rows = tool.rows();
        assert_eq!(
            player(row(rows, "/co/"), 1).unwrap().processing_since,
            Some(stamped),
            "the frame's egui time stamps the cell first drawn in flight"
        );
    }
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    {
        let rows = tool.rows();
        assert_eq!(
            player(row(rows, "/co/"), 1).unwrap().processing_since,
            Some(stamped),
            "a later frame keeps the first stamp"
        );
    }
    tool.run_log
        .append_test_events([status(1, &place, FolderStatus::Done)]);
    tool.tick(&ctx);
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    {
        let rows = tool.rows();
        assert_eq!(
            player(row(rows, "/co/"), 1).unwrap().processing_since,
            None,
            "the cell left flight: its time is forgotten"
        );
    }
    end_run(&mut tool, &ctx, release);
}

#[test]
fn a_frame_with_nothing_new_leaves_the_run_cells_version() {
    let (_temp, ctx, mut tool, release, _place) = in_flight("run_cells_stamp_version");
    let mut window = Headless::new();
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let version = tool.run_log.run_cells().version();
    let built = tool.shown_rows.rows.as_ptr();
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert_eq!(
        tool.run_log.run_cells().version(),
        version,
        "a frame that stamps nothing moves no version"
    );
    // A rebuild makes its rows while the old ones are still held, so rebuilt rows sit
    // elsewhere.
    assert_eq!(
        tool.shown_rows.rows.as_ptr(),
        built,
        "a frame that stamps nothing rebuilds no row"
    );
    end_run(&mut tool, &ctx, release);
}

// Two cells set off on different frames each keep their own frame's time, so their bars
// do not move in step.
#[test]
fn a_second_cell_in_flight_takes_its_own_frame_s_stamp() {
    let (_temp, ctx, mut tool, release, _place) = in_flight("run_cells_stamp_two");
    let mut window = Headless::new();
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let first = window.ctx.input(|input| input.time);
    let third = {
        let rows = tool.rows();
        player(row(rows, "/co/"), 3).unwrap().place.clone()
    };
    tool.run_log
        .append_test_events([status(1, &third, FolderStatus::Processing)]);
    tool.tick(&ctx);
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let second = window.ctx.input(|input| input.time);
    assert!(second > first, "premise: the second frame's time is later");
    {
        let rows = tool.rows();
        let co = row(rows, "/co/");
        assert_eq!(
            player(co, 1).unwrap().processing_since,
            Some(first),
            "the first cell keeps its own stamp"
        );
        assert_eq!(
            player(co, 3).unwrap().processing_since,
            Some(second),
            "the second cell takes the frame that first found it in flight"
        );
    }
    end_run(&mut tool, &ctx, release);
}

// The frame that stamps a cell moves the version itself, so the rows are rebuilt with its
// time even when nothing else changed since the last rebuild.
#[test]
fn a_frame_that_stamps_a_cell_moves_the_run_cells_version() {
    let (_temp, ctx, mut tool, release, _place) = in_flight("run_cells_stamp_moves");
    tool.rows();
    let version = tool.run_log.run_cells().version();
    let mut window = Headless::new();
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert!(
        tool.run_log.run_cells().version() > version,
        "a stamp the shown rows do not hold yet rebuilds them"
    );
    end_run(&mut tool, &ctx, release);
}
