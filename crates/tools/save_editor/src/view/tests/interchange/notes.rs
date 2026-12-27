use super::*;

// SE-GUI-16
#[test]
fn a_file_of_another_version_lists_its_notes_in_words() {
    let (mut view, mut window) = open_on(PesVersion::Pes17, "interchange_notes", CO);
    let mut source = SaveView::new();
    source.open(&fixture(PesVersion::Pes21, "interchange_notes_source"));
    // The stadium flag set: a false flag the PES 17 save lacks is dropped
    // with no note, so the premise needs a set one.
    let mut document = TeamToml::parse(&export(&source, CO)).expect("the export parses");
    document.team.edit_flags.stadium = Some(true);
    let path = picked(
        &mut window,
        &mut view,
        "co21.toml",
        document.to_toml().expect("the document writes").as_bytes(),
    );

    // The command line's import of the same document onto the same save.
    let save = view.session.as_ref().unwrap().path().to_owned();
    let out = save.with_file_name("OUT");
    let stdout = cli_stdout(
        save.parent().unwrap(),
        &[
            "import-toml",
            path.to_str().unwrap(),
            "--base",
            save.to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
        ],
    );
    let expected: Vec<&str> = stdout
        .lines()
        .filter(|line| line.starts_with("- Warning import_"))
        .collect();
    assert!(
        expected
            .iter()
            .any(|line| line.contains("(path=team.edit_flags.stadium)")),
        "premise: the command line notes the stadium flag: {expected:#?}"
    );

    assert_eq!(
        checkboxes(&mut window, &mut view),
        ["Stats", "Aesthetics", "Gameplan"]
    );
    let lines = panel_lines(&mut window, &mut view);
    for line in [
        "A Team TOML written from a PES 2021 save, converted to PES 2017 where it can be.",
        "Import notes (PES 2021 file onto a PES 2017 save)",
    ] {
        assert!(lines.contains(&line.to_owned()), "{line:?} in {lines:#?}");
    }

    // Each code the command line printed draws its heading, in the warning
    // colour, and no line holds the catalog's text.
    let headings = [
        (
            crate::messages::Code::ImportKeyNotInVersion,
            "Left out: PES 2017 has no place for these",
        ),
        (
            crate::messages::Code::ImportValueNotEncodable,
            "Turned off: PES 2017 lacks these",
        ),
        (
            crate::messages::Code::ImportValueCapped,
            "Changed to fit PES 2017",
        ),
        (
            crate::messages::Code::ImportSlotEmpty,
            "Skipped: the team has no player in these places",
        ),
        (
            crate::messages::Code::ImportTextCropped,
            "Shortened to fit PES 2017",
        ),
    ];
    for (code, heading) in headings {
        let printed = expected
            .iter()
            .any(|line| line.starts_with(&format!("- Warning {} ", code.as_str())));
        assert_eq!(
            lines.iter().filter(|line| line.as_str() == heading).count(),
            usize::from(printed),
            "{}'s heading once in {lines:#?}",
            code.as_str()
        );
        if printed {
            assert_no_catalog_text(&lines, [code]);
        }
    }

    // A team key's group is its subject alone, in the strong text colour.
    assert!(
        lines.contains(&"Stadium edit flag".to_owned()),
        "Stadium edit flag in {lines:#?}"
    );
    let visuals = window.ctx.style_of(window.ctx.theme()).visuals.clone();
    assert_eq!(
        painted(&mut window, &mut view, "Stadium edit flag"),
        visuals.strong_text_color(),
        "a team key in the strong text colour"
    );
    assert_eq!(
        painted(
            &mut window,
            &mut view,
            "Left out: PES 2017 has no place for these"
        ),
        visuals.warn_fg_color,
        "a heading in the warning colour"
    );

    // A team key's line starts where a players' group's title does, past the
    // triangle that opens the group.
    let (_, _, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let title = note_headers(&mut window, &mut view)
        .into_iter()
        .next()
        .expect("premise: a players' group");
    let [key_left, title_left] =
        ["Stadium edit flag", &title].map(|text| text_shape(&shapes, text).pos.x);
    assert!(
        (key_left - title_left).abs() <= 0.5,
        "the team key starts at {key_left}, {title:?} at {title_left}"
    );

    // One collapsed header per players' group, `<subject> · <n> players`,
    // its count the command line's notes of that key.
    let mut groups: Vec<(String, usize)> = Vec::new();
    for line in expected.iter().filter(|line| !line.contains("(path=team.")) {
        let key = note_group(line);
        if key.contains(" tactics.") {
            continue;
        }
        match groups.iter_mut().find(|(group, _)| *group == key) {
            Some((_, count)) => *count += 1,
            None => groups.push((key, 1)),
        }
    }
    assert!(
        groups
            .iter()
            .filter(|(key, _)| key.starts_with("import_key_not_in_version "))
            .count()
            > 1,
        "premise: several Left out groups of one kind: {groups:#?}"
    );
    let (stat, players) = groups
        .iter()
        .find_map(|(key, count)| {
            let stat = key.strip_prefix("import_key_not_in_version players.*.stats.")?;
            Some((stat.to_owned(), *count))
        })
        .expect("premise: a stat the save's version does not store");
    assert!(players > 1, "premise: several players' {stat}");
    let headers = note_headers(&mut window, &mut view);
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(
        nodes_in_window(&pairs, TITLE)
            .into_iter()
            .filter(|(_, node)| node.role() == Role::DisclosureTriangle)
            .all(|(_, node)| node.is_expanded() != Some(true)),
        "every group starts collapsed"
    );
    let stat_header = format!(
        "{} \u{b7} {players} players",
        pes_savefile::interchange::team_toml::labels::stat_name(PesVersion::Pes17, &stat)
    );
    assert!(
        headers.contains(&stat_header),
        "{stat_header:?} in {headers:#?}"
    );
    let mut shown_counts: Vec<usize> = headers
        .iter()
        .map(|header| header_players(header))
        .collect();
    let mut counts: Vec<usize> = groups.iter().map(|(_, count)| *count).collect();
    shown_counts.sort_unstable();
    counts.sort_unstable();
    assert_eq!(shown_counts, counts, "one header per players' group");

    // Opened, no line speaks the command line's words.
    open_note_groups(&mut window, &mut view);
    let lines = panel_lines(&mut window, &mut view);
    assert!(
        !lines
            .iter()
            .any(|line| line.contains("import_") || line.contains("path=")),
        "no code or key path drawn: {lines:#?}"
    );

    // The top players' group's first row: the place of the command line's
    // first player note, the target's player at that place, no detail.
    let place = expected
        .iter()
        .find_map(|line| line.split_once("(path=players.")?.1.split_once('.'))
        .map(|(place, _)| place.to_owned())
        .expect("premise: a player's note");
    let at: usize = place.parse().expect("a place");
    let player = team_entry(&view, CO).roster[at - 1].player_id;
    let name = pes_savefile::model::names::display_name(&player_entry(&view, player).name);
    assert_eq!(
        row_of_group(&mut window, &mut view, &stat_header, &place),
        [place.clone(), name]
    );
}

// A tactics key's group names what its notes carry after its subject, on
// its one line: an instruction PES 17 lacks, written off, is named there
// or nowhere.
// SE-GUI-68
#[test]
fn a_tactics_keys_note_names_the_instruction_written_off() {
    use pes_savefile::model::instruction::Instruction;
    use pes_savefile::model::tactics::AdvancedInstruction;
    use pes_savefile::schema::instruction::encode;

    let (mut view, mut window) = open_on(PesVersion::Pes17, "interchange_note_instruction", CO);
    let mut source = SaveView::new();
    source.open(&fixture(
        PesVersion::Pes21,
        "interchange_note_instruction_source",
    ));
    assert_eq!(
        encode(PesVersion::Pes17, Instruction::WingBack),
        None,
        "premise: PES 17 has no Wing-Back"
    );
    let mut team = team_entry(&source, CO);
    let stored = |instruction| AdvancedInstruction {
        instruction: encode(PesVersion::Pes21, instruction).expect("a PES 21 instruction"),
        player: 0,
    };
    team.tactics.presets[0].attack_instructions =
        Some([stored(Instruction::WingBack), stored(Instruction::Off)]);
    source.session.as_mut().unwrap().edit_team(1, team);
    picked(
        &mut window,
        &mut view,
        "co21.toml",
        export(&source, CO).as_bytes(),
    );

    let lines = panel_lines(&mut window, &mut view);
    assert!(
        lines.contains(&"Preset 1 attacking instructions: Wing-Back".to_owned()),
        "the subject and the instruction on one line: {lines:#?}"
    );
}

// A note that carries a detail draws it on its player's row: the opened
// group's first row is the place, the target's player at that place and
// the changed value.
// SE-GUI-68
#[test]
fn an_opened_groups_row_draws_the_place_the_player_and_the_detail() {
    let (mut view, mut window) = open_on(PesVersion::Pes17, "interchange_note_detail", CO);
    picked(&mut window, &mut view, SQUAD_19, &lib_fixture(SQUAD_19));
    let header = "Goal celebration 1 motion \u{b7} 23 players";
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let id = nodes_in_window(&pairs, TITLE)
        .into_iter()
        .find(|(_, node)| node.role() == Role::DisclosureTriangle && node.label() == Some(header))
        .map(|(id, _)| id)
        .unwrap_or_else(|| panic!("the {header:?} group"));
    action_click(&mut window, &mut view, id);

    // The group's container holds its header and, opened, its rows: each
    // row a container of labels. Read from the tree, since a row scrolled
    // out of the pairing list keeps its node where it would stand.
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let by_id: HashMap<accesskit::NodeId, &accesskit::Node> =
        pairs.iter().map(|(id, node)| (*id, node)).collect();
    let (_, group) = nodes_in_window(&pairs, TITLE)
        .into_iter()
        .find(|(_, node)| node.children().contains(&id))
        .expect("the group's container");
    let mut stack: Vec<accesskit::NodeId> = group.children().iter().rev().copied().collect();
    let mut row = Vec::new();
    while let Some(next) = stack.pop() {
        let children = by_id[&next].children();
        if !children.is_empty()
            && children
                .iter()
                .all(|child| by_id[child].role() == Role::Label)
        {
            row = children
                .iter()
                .filter_map(|child| by_id[child].value())
                .collect();
            break;
        }
        stack.extend(children.iter().rev());
    }
    let player = team_entry(&view, CO).roster[0].player_id;
    let name = pes_savefile::model::names::display_name(&player_entry(&view, player).name);
    assert_eq!(row, ["01", name.as_str(), "127 \u{2192} 122"]);
}

// The pairing list above the Sections row and the note groups under it
// share the room the screen has, so Apply stays inside the shortest pane
// a member sees: a window at its 600-point minimum height and the design
// width (zoom 1), the status bar's 24 points off.
#[test]
fn apply_stays_inside_the_shortest_window_with_a_pairing_and_notes() {
    let (mut view, mut window, pane) = squad_short_window("interchange_short_window", SQUAD_19);

    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let nodes = nodes_in_window(&pairs, TITLE);
    assert!(
        nodes
            .iter()
            .any(|(_, node)| node.value() == Some("Who gets which record")),
        "premise: the pairing list is drawn"
    );
    assert!(
        nodes
            .iter()
            .any(|(_, node)| node.role() == Role::DisclosureTriangle),
        "premise: the note groups are drawn"
    );
    let bounds = |role: Role, label: &str| {
        nodes
            .iter()
            .find(|(_, node)| node.role() == role && node.label() == Some(label))
            .and_then(|(_, node)| node.bounds())
            .unwrap_or_else(|| panic!("the {label:?} {role:?}"))
    };
    let (panel, apply) = (bounds(Role::Window, TITLE), bounds(Role::Button, "Apply"));
    assert!(
        apply.y0 >= panel.y0 && apply.y1 <= panel.y1,
        "Apply {apply:?} inside the panel {panel:?}"
    );
    assert!(
        apply.y1 <= f64::from(pane.y),
        "Apply {apply:?} inside the {pane:?} pane"
    );
    // Each list's scroll bar spans its viewport's height; the pairing's is
    // the upper one.
    let mut bars: Vec<accesskit::Rect> = nodes
        .iter()
        .filter(|(_, node)| node.role() == Role::ScrollBar)
        .filter_map(|(_, node)| node.bounds())
        .collect();
    bars.sort_by(|a, b| a.y0.total_cmp(&b.y0));
    let [pairing, notes] = bars[..] else {
        panic!("two scroll bars, the pairing's and the notes': {bars:?}")
    };
    let (pairing, notes) = (pairing.height(), notes.height());
    for (list, height) in [("pairing", pairing), ("notes", notes)] {
        assert!(
            height < f64::from(LIST_HEIGHT),
            "the {list} list {height} saturates under {LIST_HEIGHT} on this screen"
        );
    }
    // The notes' room is measured rather than their drawn height: the
    // screen's bottom less the window's margin and the list's top, under
    // which no line shows here — the file is neither applied nor one the
    // team already holds — so nothing is reserved for it. Their groups
    // overflow (the two scroll bars above), so their scroll bar spans
    // that room.
    let style = window.ctx.style_of(window.ctx.theme());
    let bottom = f64::from(window.ctx.content_rect().bottom())
        - f64::from(egui::Frame::window(style.as_ref()).total_margin().bottom);
    let notes_room = (bottom - bars[1].y0).min(f64::from(LIST_HEIGHT));
    assert!(
        (notes - notes_room).abs() <= 1.0,
        "the notes' scroll bar ({notes}) spans their room ({notes_room})"
    );
    // The pairing takes half the room it measures above itself; the notes
    // take what is left once the sections row and the notes' heading are
    // drawn, which the pairing's share reserves from the style's row
    // heights rather than measuring, so the two rooms agree to within one
    // widget row, Apply's height.
    assert!(
        (pairing - notes_room).abs() <= apply.height(),
        "the pairing's share ({pairing}) and the notes' room ({notes_room}) agree within a row ({})",
        apply.height()
    );
}

// Another file picked starts both lists at their tops, however far the last
// file's were scrolled.
#[test]
fn another_file_starts_its_pairing_and_its_notes_at_the_top() {
    let (mut view, mut window, _) = squad_short_window("interchange_lists_at_top", SQUAD_19);
    // Each list's heading, with its first row's place under it: the slot of
    // the pairing's, the notes' first group.
    let lists = |window: &mut Headless, view: &mut SaveView| {
        let nodes = panel_nodes(window, view);
        let first = |of: &dyn Fn(&accesskit::Node) -> bool| {
            nodes
                .iter()
                .filter(|node| of(node))
                .filter_map(accesskit::Node::bounds)
                .min_by(|a, b| a.y0.total_cmp(&b.y0))
                .expect("both lists are drawn")
        };
        let text = |node: &accesskit::Node, start: &str| {
            node.value().is_some_and(|value| value.starts_with(start))
        };
        [
            (
                first(&|node| text(node, "Who gets which record")),
                first(&|node| node.value() == Some("01")),
            ),
            (
                first(&|node| text(node, "Import notes (")),
                first(&|node| node.role() == Role::DisclosureTriangle),
            ),
        ]
        .map(|(heading, row)| (heading, row.y0 - heading.y0))
    };
    let places =
        |window: &mut Headless, view: &mut SaveView| lists(window, view).map(|(_, place)| place);
    let tops = places(&mut window, &mut view);
    for (heading, _) in lists(&mut window, &mut view) {
        let at = egui::pos2(heading.x0 as f32 + 20.0, heading.y1 as f32 + 40.0);
        let wheel = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, -3.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::NONE,
        };
        window.frame(vec![egui::Event::PointerMoved(at), wheel], |ui| {
            show(ui, &mut view, &|| Vec::new())
        });
        idle_frames(&mut window, &mut view, 30);
    }
    let scrolled = places(&mut window, &mut view);
    assert!(
        scrolled[0] < tops[0] && scrolled[1] < tops[1],
        "premise: both lists scrolled from {tops:?}: {scrolled:?}"
    );
    let other = beside_save(&view, "other.4ccs", &lib_fixture(SQUAD_19));
    pick(&mut window, &mut view, other);
    assert_eq!(places(&mut window, &mut view), tops);
}

// A squad file of the save's own version brings no notes, so the pairing
// list has the room above the Sections row to itself: even in the
// shortest window that room is over the list's cap, and the list reaches
// the cap rather than stopping at the panel's height of the frame before.
#[test]
fn the_pairing_reaches_its_cap_in_the_shortest_window_with_no_notes() {
    let (mut view, _) = open_on(PesVersion::Pes19, "interchange_short_window_no_notes", CO);
    let pane = egui::vec2(DEFAULT_PANE.x, 600.0 - 24.0);
    let mut window = Headless::sized(pane.x, pane.y);
    picked(&mut window, &mut view, SQUAD_19, &lib_fixture(SQUAD_19));

    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let nodes = nodes_in_window(&pairs, TITLE);
    assert!(
        nodes
            .iter()
            .any(|(_, node)| node.value() == Some("Who gets which record")),
        "premise: the pairing list is drawn"
    );
    assert!(
        !nodes.iter().any(|(_, node)| node
            .value()
            .is_some_and(|text| text.starts_with("Import notes"))),
        "premise: no notes are drawn"
    );
    let bars: Vec<accesskit::Rect> = nodes
        .iter()
        .filter(|(_, node)| node.role() == Role::ScrollBar)
        .filter_map(|(_, node)| node.bounds())
        .collect();
    let [bar] = bars[..] else {
        panic!("premise: one scroll bar, the pairing's, its rows overflowing: {bars:?}")
    };
    assert!(
        (bar.height() - f64::from(LIST_HEIGHT)).abs() <= 1.0,
        "the pairing's scroll bar ({}) spans its cap ({LIST_HEIGHT})",
        bar.height()
    );
}

// The lists' room keeps the window's bottom margin and the line under
// Apply off the screen's bottom, so the line that shows once Apply is
// clicked fits the shortest window as it stands. A room that added the
// margin instead of taking it away would leave the window taller than
// the screen once the line shows, and egui would push it up the screen
// frame after frame.
#[test]
fn the_panel_holds_still_once_the_line_under_apply_shows_in_the_shortest_window() {
    let (mut view, mut window, _) =
        squad_short_window("interchange_short_window_applied", SQUAD_19);
    let opened = panel_top(&mut window, &mut view);
    let apply = panel_node(&mut window, &mut view, Role::Button, "Apply").expect("Apply");
    assert!(!apply.is_disabled(), "premise: Apply is enabled");

    click(&mut window, &apply, &mut view);

    let applied = format!("Applied {SQUAD_19}. The changes stay unsaved until you click Save.");
    let lines = panel_lines(&mut window, &mut view);
    assert!(
        lines.contains(&applied),
        "premise: {applied:?} under Apply in {lines:#?}"
    );
    for frame in 0..3 {
        assert_eq!(
            panel_top(&mut window, &mut view),
            opened,
            "the panel's top on frame {frame} after Apply"
        );
    }
}

// The same scene with the squad file picked under a name long enough to
// wrap the Applied line: the room the lists keep for it is its laid-out
// height, so the panel's top still holds still over the frames after
// Apply.
#[test]
fn the_panel_holds_still_with_a_wrapped_applied_line_in_the_shortest_window() {
    let name = "a_rather_long_squad_file_name_to_wrap_the_line.4ccs";
    let (mut view, mut window, _) =
        squad_short_window("interchange_short_window_applied_wrap", name);
    let opened = panel_top(&mut window, &mut view);
    let apply = panel_node(&mut window, &mut view, Role::Button, "Apply").expect("Apply");
    assert!(!apply.is_disabled(), "premise: Apply is enabled");

    click(&mut window, &apply, &mut view);

    let applied = format!("Applied {name}. The changes stay unsaved until you click Save.");
    let lines = panel_lines(&mut window, &mut view);
    assert!(
        lines.contains(&applied),
        "premise: {applied:?} under Apply in {lines:#?}"
    );
    let (line_height, _, _) = window.frame(Vec::new(), |ui| {
        ui.text_style_height(&egui::TextStyle::Body)
    });
    let bounds = panel_nodes(&mut window, &mut view)
        .into_iter()
        .find(|node| node.role() == Role::Label && node.value() == Some(applied.as_str()))
        .and_then(|node| node.bounds())
        .expect("the Applied line is drawn");
    assert!(
        bounds.height() > 1.5 * f64::from(line_height),
        "premise: the Applied line wraps: {bounds:?} over {line_height}"
    );
    // The lists and the line fill the screen: the line ends at the window's
    // bottom margin, and the two lists are as high as each other, the gap
    // over the lower one counted with it.
    let style = window.ctx.style_of(window.ctx.theme());
    let margin = f64::from(egui::Frame::window(&style).total_margin().bottom);
    assert!(
        (f64::from(window.screen.y) - margin - bounds.y1).abs() <= 0.5,
        "the line {bounds:?} ends {margin} over the screen's bottom"
    );
    let mut bars: Vec<accesskit::Rect> = panel_nodes(&mut window, &mut view)
        .iter()
        .filter(|node| node.role() == Role::ScrollBar)
        .filter_map(|node| node.bounds())
        .collect();
    bars.sort_by(|a, b| a.y0.total_cmp(&b.y0));
    let [pairing, notes] = bars[..] else {
        panic!("premise: two scroll bars, the pairing's and the notes': {bars:?}")
    };
    let gap = f64::from(style.spacing.item_spacing.y);
    assert!(
        (pairing.height() - notes.height() - gap).abs() <= 0.5,
        "the pairing list ({}) and the notes ({}) share the room",
        pairing.height(),
        notes.height()
    );
    for frame in 0..3 {
        assert_eq!(
            panel_top(&mut window, &mut view),
            opened,
            "the panel's top on frame {frame} after Apply"
        );
    }
}

// SE-GUI-68
#[test]
fn every_empty_place_a_file_names_is_one_group() {
    // PES 21's team 701 fills places 01 to 23 of its 32.
    let (mut view, mut window) = open_on(PesVersion::Pes21, "interchange_empty_places", 701);
    let team = team_entry(&view, 701);
    assert_eq!(
        team.roster.iter().position(|slot| slot.player_id == 0),
        Some(23),
        "premise: places 01 to 23 filled"
    );
    assert_eq!(team.roster[24].player_id, 0, "premise: place 25 empty");
    let text = "[players.24]\nname = \"GHOST\"\n\n[players.25]\nname = \"GHOST\"\n";
    picked(&mut window, &mut view, "ghosts.toml", text.as_bytes());

    assert_eq!(
        note_headers(&mut window, &mut view),
        ["Empty roster slot \u{b7} 2 players"]
    );

    // Opened, it lists each place, and says that no player stands there.
    open_note_groups(&mut window, &mut view);
    for place in ["24", "25"] {
        assert_eq!(
            row_of(&mut window, &mut view, place),
            [place, "(empty slot)"]
        );
    }
}

/// No line of `lines` holds the catalog's `when` text of each `code`.
fn assert_no_catalog_text(
    lines: &[String],
    codes: impl IntoIterator<Item = crate::messages::Code>,
) {
    for code in codes {
        let message = crate::messages::message(code, Vec::new());
        let (when, _) = crate::messages::when_and_effect(&message);
        assert!(
            !lines.iter().any(|line| line.contains(when)),
            "no catalog text of {code:?} drawn: {lines:#?}"
        );
    }
}

/// The players' groups' headers, top to bottom.
fn note_headers(window: &mut Headless, view: &mut SaveView) -> Vec<String> {
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    let mut headers: Vec<(f64, String)> = nodes_in_window(&pairs, TITLE)
        .into_iter()
        .filter(|(_, node)| node.role() == Role::DisclosureTriangle)
        .map(|(_, node)| {
            (
                node.bounds().expect("drawn bounds").y0,
                node.label().expect("a labeled header").to_owned(),
            )
        })
        .collect();
    headers.sort_by(|a, b| a.0.partial_cmp(&b.0).expect("drawn bounds"));
    headers.into_iter().map(|(_, header)| header).collect()
}

/// The group of the command line's note `line` (`- Warning <code>
/// (<key>=<value>, …)`): its code and its path, a player's `players.NN.`
/// written `players.*.`; every empty slot's note is its code alone.
fn note_group(line: &str) -> String {
    let (code, context) = line
        .strip_prefix("- Warning ")
        .and_then(|rest| rest.split_once(" ("))
        .unwrap_or_else(|| panic!("a note line: {line:?}"));
    let (key, at) = context.split_once('=').expect("a context key");
    if key == "slot" {
        return code.to_owned();
    }
    let at = at.split([',', ')']).next().expect("a context value");
    let at = match at
        .strip_prefix("players.")
        .and_then(|rest| rest.split_once('.'))
    {
        Some((_, tail)) => format!("players.*.{tail}"),
        None => at.to_owned(),
    };
    format!("{code} {at}")
}

// SE-GUI-16
#[test]
fn a_refusal_of_a_chosen_section_stands_under_the_choices_until_it_is_unticked() {
    let (mut view, mut window) = open_on(PesVersion::Pes19, "interchange_refusal", THREE);
    let text = export(&view, CO);
    let name_line = "name = \"/co/\"";
    assert_eq!(text.matches(name_line).count(), 1, "premise: [team] name");
    let edited = text.replacen(name_line, &format!("name = \"{}\"", "X".repeat(200)), 1);
    let document = TeamToml::parse(&edited).expect("the edited text parses");
    let refusal = document
        .apply(
            PesVersion::Pes19,
            &mut team_entry(&view, THREE),
            &mut rostered(&view, THREE),
        )
        .expect_err("premise: the lib refuses the long team name")
        .to_string();
    picked(&mut window, &mut view, "long.toml", edited.as_bytes());

    let lines = panel_lines(&mut window, &mut view);
    let at = |text: &str| lines.iter().position(|line| line == text);
    let refused = at(&refusal).unwrap_or_else(|| panic!("{refusal:?} in {lines:#?}"));
    assert!(
        at("Gameplan").is_some_and(|choice| choice < refused),
        "under the choices"
    );
    assert!(
        at("Apply").is_some_and(|apply| apply < refused),
        "below the Sections row Apply ends"
    );
    let error = window
        .ctx
        .style_of(window.ctx.theme())
        .visuals
        .error_fg_color;
    assert_eq!(
        painted(&mut window, &mut view, &refusal),
        error,
        "the refusal in the error colour"
    );
    assert_eq!(
        checkboxes(&mut window, &mut view),
        ["Stats", "Aesthetics", "Gameplan"]
    );
    assert!(
        apply_button(&mut window, &mut view).is_disabled(),
        "Apply is disabled"
    );

    toggle(&mut window, &mut view, "Stats");
    assert!(
        !panel_lines(&mut window, &mut view).contains(&refusal),
        "the refusal goes with stats"
    );
    assert!(
        !apply_button(&mut window, &mut view).is_disabled(),
        "Apply is enabled"
    );
}

// Each note code draws one heading saying what happened to its groups, in
// a fixed order whatever order the import gave the notes, the catalog's
// text nowhere a line.
// SE-GUI-68
#[test]
fn the_notes_head_by_what_happened_in_a_fixed_order() {
    // PES 21's team 701 fills places 01 to 23 of its 32 (the premise of
    // `every_empty_place_a_file_names_is_one_group`).
    let (mut view, mut window) = open_on(PesVersion::Pes21, "interchange_note_heads", 701);
    let text = "pes_version = 17\n\n[team.edit_flags]\nstrip = true\n\n\
                [players.01.appearance]\nskin_color = \"white\"\n\n\
                [players.24]\nname = \"GHOST\"\n";
    picked(&mut window, &mut view, "heads.toml", text.as_bytes());

    let lines = panel_lines(&mut window, &mut view);
    for heading in [
        "Skipped: the team has no player in these places",
        "Left out: PES 2021 has no place for these",
    ] {
        assert!(
            lines.contains(&heading.to_owned()),
            "{heading:?} in {lines:#?}"
        );
    }
    let order = [
        "Skipped: the team has no player in these places",
        "Empty roster slot \u{b7} 1 player",
        "Left out: PES 2021 has no place for these",
        "Strip edit flag",
        "Changed to fit PES 2021",
        "Skin \u{b7} 1 player",
    ]
    .map(|line| {
        lines
            .iter()
            .position(|drawn| drawn == line)
            .unwrap_or_else(|| panic!("{line:?} in {lines:#?}"))
    });
    assert!(
        order.windows(2).all(|pair| pair[0] < pair[1]),
        "each group under its own heading: {lines:#?}"
    );
    assert_no_catalog_text(
        &lines,
        [
            crate::messages::Code::ImportSlotEmpty,
            crate::messages::Code::ImportKeyNotInVersion,
            crate::messages::Code::ImportValueCapped,
        ],
    );

    for (heading, code) in [
        (
            "Skipped: the team has no player in these places",
            crate::messages::Code::ImportSlotEmpty,
        ),
        (
            "Left out: PES 2021 has no place for these",
            crate::messages::Code::ImportKeyNotInVersion,
        ),
        (
            "Changed to fit PES 2021",
            crate::messages::Code::ImportValueCapped,
        ),
    ] {
        let node = panel_nodes(&mut window, &mut view)
            .into_iter()
            .find(|node| node.role() == Role::Label && node.value() == Some(heading))
            .unwrap_or_else(|| panic!("the {heading:?} label"));
        let message = crate::messages::message(code, Vec::new());
        let (when, effect) = crate::messages::when_and_effect(&message);
        assert_eq!(
            tooltip_containing(&mut window, &mut view, centre(&node), "The team file"),
            Some(format!("{when} {effect}")),
            "{heading:?}'s tooltip"
        );
    }
}

// A note kind's heading says what happened to its groups, the save's
// version as the "Import notes" line spells it; the headings draw in a
// fixed order whatever order the kinds arrive, a repeated kind once.
#[test]
fn the_heading_function_words_each_code_and_fixes_their_order() {
    use crate::view::interchange::NoteKind;

    let version = PesVersion::Pes20;
    for (kind, heading) in [
        (
            NoteKind::EmptySlot,
            "Skipped: the team has no player in these places",
        ),
        (
            NoteKind::NotInThisVersion,
            "Left out: PES 2020 has no place for these",
        ),
        (NoteKind::NotEncodable, "Turned off: PES 2020 lacks these"),
        (NoteKind::TextCropped, "Shortened to fit PES 2020"),
        (NoteKind::Capped, "Changed to fit PES 2020"),
    ] {
        assert_eq!(
            crate::view::interchange::note_heading(kind, version),
            heading,
            "{kind:?}"
        );
    }
    let ordered = crate::view::interchange::note_headings(
        [
            NoteKind::Capped,
            NoteKind::TextCropped,
            NoteKind::NotEncodable,
            NoteKind::NotInThisVersion,
            NoteKind::EmptySlot,
            NoteKind::NotInThisVersion,
        ],
        version,
    );
    assert_eq!(
        ordered.iter().map(|(kind, _)| *kind).collect::<Vec<_>>(),
        [
            NoteKind::EmptySlot,
            NoteKind::NotInThisVersion,
            NoteKind::NotEncodable,
            NoteKind::TextCropped,
            NoteKind::Capped,
        ],
        "the fixed order, not the given one, a repeat once"
    );
}

// A team key's note line wraps inside the panel instead of widening it:
// the window is dragged narrow before the file is picked, and a line
// wider than it leaves its width as the pick found it.
// SE-GUI-68
#[test]
fn a_long_team_key_line_wraps_instead_of_widening_the_panel() {
    let (mut view, mut window) = open_on(PesVersion::Pes17, "interchange_note_wrap", CO);
    open_panel(&mut window, &mut view);

    // Drag the bottom-right resize corner far left, past where the
    // narrowest width puts it.
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let frame = nodes_in_window(&pairs, TITLE)
        .into_iter()
        .find(|(_, node)| node.role() == Role::Window)
        .and_then(|(_, node)| node.bounds())
        .expect("the panel's frame");
    let (_, handle) = pairs
        .iter()
        .filter(|(_, node)| {
            node.role() == Role::Splitter
                && node.label() == Some("Resize window bottom-right corner")
        })
        .min_by(|(_, a), (_, b)| {
            ((a.bounds().unwrap().x1 - frame.x1).abs())
                .total_cmp(&(b.bounds().unwrap().x1 - frame.x1).abs())
        })
        .expect("the resize corner");
    let from = centre(handle);
    drag(
        &mut window,
        from,
        egui::pos2(frame.x0 as f32 + 20.0, from.y),
        &mut view,
    );
    let width_before = panel_node(&mut window, &mut view, Role::Window, TITLE)
        .and_then(|node| node.bounds())
        .expect("the panel before the pick")
        .width();

    // PES 19 stores False Winger and Wing-Back; PES 17 lacks both, so
    // both are written off and named on the attacking instructions' line.
    let line = "Preset 1 attacking instructions: False Winger, Wing-Back";
    let font = egui::TextStyle::Body.resolve(&window.ctx.style_of(window.ctx.theme()));
    let one_line = window.ctx.fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(line.to_owned(), font, egui::Color32::WHITE)
            .size()
            .x
    });
    assert!(
        f64::from(one_line) > width_before,
        "premise: the one-line width {one_line} exceeds the window width {width_before}"
    );
    let text = concat!(
        "pes_version = 19\n\n",
        "[tactics.preset_1.instructions]\n",
        "attack = [{ instruction = \"false_winger\", player = 0 }, { instruction = \"wing_back\", player = 0 }]\n",
        "defence = [{ instruction = \"off\", player = 0 }, { instruction = \"off\", player = 0 }]\n",
    );
    let path = beside_save(&view, "instructions.toml", text.as_bytes());
    pick(&mut window, &mut view, path);
    let lines = panel_lines(&mut window, &mut view);
    assert!(
        lines.iter().any(|drawn| drawn == line),
        "the whole line's text in {lines:#?}"
    );
    let (line_height, _, _) = window.frame(Vec::new(), |ui| {
        ui.text_style_height(&egui::TextStyle::Body)
    });
    let bounds = panel_nodes(&mut window, &mut view)
        .into_iter()
        .find(|node| node.role() == Role::Label && node.value() == Some(line))
        .and_then(|node| node.bounds())
        .expect("the note line is drawn");
    assert!(
        bounds.height() >= 2.0 * f64::from(line_height) - 0.5,
        "the line is painted on more than one row: {bounds:?}"
    );
    let width_after = panel_node(&mut window, &mut view, Role::Window, TITLE)
        .and_then(|node| node.bounds())
        .expect("the panel after the pick")
        .width();
    assert_eq!(
        width_after, width_before,
        "the line wraps instead of widening the window"
    );
}

// A capped note's values read as the views spell them: a label without
// its TOML quotes and capitalized (`Custom → Light`), a number bare
// (`19 → 0`).
// SE-GUI-68
#[test]
fn a_capped_notes_values_read_as_the_views_spell_them() {
    let (mut view, mut window) = open_on(PesVersion::Pes19, "interchange_note_values", CO);
    // PES 19 has no custom skin and a measured cheek-type cap (5, under
    // the field's widest 14); the PES 21 document's values are over both.
    let cap = pes_savefile::schema::limits::face_type_cap(
        PesVersion::Pes19,
        pes_savefile::schema::ingame_face::IngameFaceField::CheekType,
    )
    .expect("a PES 19 cap");
    let mut document = TeamToml::parse("pes_version = 21\n").expect("parses");
    let player = document.players.entry(1).or_default();
    player.appearance.skin_color = Some(7);
    player.appearance.face.cheek_type = Some(cap + 1);
    let text = document.to_toml().expect("the document writes");
    picked(&mut window, &mut view, "caps.toml", text.as_bytes());

    open_note_groups(&mut window, &mut view);
    let lines = panel_lines(&mut window, &mut view);
    for line in [
        "Custom \u{2192} Light".to_owned(),
        format!("{} \u{2192} 0", cap + 1),
    ] {
        assert!(lines.contains(&line), "{line:?} in {lines:#?}");
    }
}
