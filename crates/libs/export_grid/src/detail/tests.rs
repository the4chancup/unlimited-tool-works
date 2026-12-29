use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};
use std::hash::{BuildHasher as _, BuildHasherDefault, DefaultHasher};
use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::Duration;

use egui::epaint::Shape;
use egui::epaint::text::ByteRangeExt as _;
use studio_core::{Disposition, ExportId, LogLine};
use vtree::ScopePath;

use super::*;
use crate::cells::{Checking, StateWords, Width};
use crate::grid::show;
use crate::rows::{
    Columns, FixButton, GridButton, IdCell, Line, OpenButton, RowChoice, RowMessage, WindowLook,
};
use crate::testing::{COLUMNS, Drawn, Headless, dark, press, release, repeated, wheel};

mod findings;
mod fixes;
mod label_menu;
mod sizes;
mod ticks;
mod title_row;
mod window;

/// More than egui's 0.3 s between the clicks of a double-click: two clicks this far apart
/// are two clicks.
const APART: f64 = 0.5;

/// A finding of the Compiler's `code` at `severity` about `scope`.
fn finding(
    code: &'static str,
    severity: Severity,
    scope: Scope,
    context: &[(&str, &str)],
) -> Message {
    Message {
        code: MessageCode {
            tool_id: "compiler",
            code: Cow::Borrowed(code),
        },
        severity,
        disposition: Disposition::Keep,
        scope,
        context: context
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect(),
    }
}

/// `message` with `disposition` in place of `finding`'s `Keep`.
fn disposed(message: Message, disposition: Disposition) -> Message {
    Message {
        disposition,
        ..message
    }
}

/// The folder `path` of the export.
fn folder(path: &str) -> Scope {
    Scope::Folder {
        export_id: ExportId(1),
        path: ScopePath::new(path).unwrap(),
    }
}

/// The Compiler's catalog rows of the scene's codes.
fn catalog() -> Vec<CatalogRow> {
    [
        (
            "fpc_conflict",
            "Error",
            "A player folder holds both `fpc_on` and `fpc_off`.",
            "The folder is left out. Keep one marker.",
        ),
        (
            "fmdl_weights_not_normalized",
            "Info",
            "In PES 2018 to 2021, a vertex's weights sum to neither 255 nor 0.",
            "Nothing to do.",
        ),
        (
            "file_not_used",
            "Warning",
            "A file sits where the folder allows it, but nothing reads it.",
            "The file is left out.",
        ),
        (
            "shared_folder_orphaned",
            "Warning",
            "A shared `Faces/`, `Boots/` or `Gloves/` folder is linked by no player.",
            "The folder is ignored.",
        ),
    ]
    .map(|(code, severity, when, effect)| CatalogRow {
        code,
        severity,
        when,
        effect,
    })
    .to_vec()
}

/// `count` Warnings about one folder, told apart by their `slot`, `slot=01` the first.
fn warnings(count: usize) -> Vec<Message> {
    let warning = |slot: usize| {
        let slot = format!("{slot:02}");
        finding(
            "shared_folder_orphaned",
            Severity::Warning,
            folder("Boots/Solo"),
            &[("slot", &slot)],
        )
    };
    (1..=count).map(warning).collect()
}

/// A checked cell showing `text` for the folder `place` of the export, holding `messages`.
fn cell(text: &str, place: &str, messages: Vec<Message>) -> Cell {
    let outline = match messages.iter().map(|message| message.severity).max() {
        Some(Severity::Error | Severity::Fatal) => Some(Outline::Error),
        Some(Severity::Warning) => Some(Outline::Warning),
        Some(Severity::Info) | None => None,
    };
    Cell {
        outline,
        messages,
        place: place.to_owned(),
        open: Some(Open::Folder(
            PathBuf::from("exports/co Midcup Map").join(place),
        )),
        ..Cell::new(text, CellState::FullOk)
    }
}

/// The scene's pictures and their sizes in texels: /co/'s logo (40 × 40, smaller than the
/// box), its goalkeeper kit's texture (400 × 200, 2:1, larger than the box), player 01's
/// portrait in his folder and the `Portraits/` files of every slot but 20 (2:3, a
/// portrait's shape).
fn pictures() -> Vec<(String, [usize; 2])> {
    let mut pictures = vec![
        (LOGO.to_owned(), [40, 40]),
        (KIT.to_owned(), [400, 200]),
        (PORTRAIT_01.to_owned(), [2, 3]),
    ];
    pictures.extend(
        (1..=23)
            .filter(|slot| *slot != 20)
            .map(|slot| (portraits_file(slot), [2, 3])),
    );
    pictures
}

const LOGO: &str = "logo.png";
const KIT: &str = "Kits/g1/kit.dds";
const PORTRAIT_01: &str = "Players/01 - A/portrait.dds";

/// The `Portraits/` file of player `slot`.
fn portraits_file(slot: u8) -> String {
    format!("Portraits/{slot:02}.dds")
}

/// The picture `path` of /co/'s export.
fn picture(path: &str) -> PictureFile {
    PictureFile {
        export: PathBuf::from("exports/co Midcup Map"),
        path: path.to_owned(),
        kept: None,
    }
}

// Files that all hash alike would make each lookup go through every picture held.
#[test]
fn a_picture_file_hashes_by_its_export_and_its_path() {
    let hash = |file: &PictureFile| BuildHasherDefault::<DefaultHasher>::default().hash_one(file);
    let logo = picture(LOGO);
    let of_another_export = PictureFile {
        export: PathBuf::from("exports/a Midcup Map"),
        ..logo.clone()
    };
    assert_ne!(hash(&logo), hash(&picture(KIT)));
    assert_ne!(hash(&logo), hash(&of_another_export));
}

/// /co/'s row: its label holds an orphaned shared folder's Warning; players 01 (clean)
/// and 03 (an Info, then an Error, as the check reported them); the portraits, which have
/// no folder to open; the goalkeeper kit and K6, which the window covers at its first
/// place. Its log lines are its three findings'. Its boxes show its logo, 01's portrait
/// (03 has none), the kit's texture, and every portrait but 20's; the portraits cell is
/// drawn without the logo, so its last tile reads "No logo".
fn co_row() -> Row {
    let orphaned = finding(
        "shared_folder_orphaned",
        Severity::Warning,
        folder("Boots/Solo"),
        &[],
    );
    let weights = finding(
        "fmdl_weights_not_normalized",
        Severity::Info,
        folder("Players/03 - B"),
        &[("file", "boots.fmdl"), ("count", "1662")],
    );
    let fpc = finding(
        "fpc_conflict",
        Severity::Error,
        folder("Players/03 - B"),
        &[],
    );
    let log_lines = [&orphaned, &weights, &fpc]
        .map(|message| LogLine::finding(Some("/co/"), message).text())
        .to_vec();
    let player = |portrait: Option<&str>| TopBox::Player {
        portrait: portrait.map(picture),
        logo: Some(picture(LOGO)),
    };
    let mut players = vec![Position::Empty; 23];
    players[0] = Position::Cell(Box::new(Cell {
        top: player(Some(PORTRAIT_01)),
        ..cell("01", "Players/01 - A", Vec::new())
    }));
    players[2] = Position::Cell(Box::new(Cell {
        top: player(None),
        ..cell("03", "Players/03 - B", vec![weights, fpc])
    }));
    let portraits = Cell {
        width: Width::Wide,
        open: None,
        top: TopBox::Portraits {
            portraits: (1..=23)
                .map(|slot| (slot != 20).then(|| picture(&portraits_file(slot))))
                .collect(),
            logo: None,
        },
        ..cell("2/2", "Portraits in the player folders", Vec::new())
    };
    let mut kits = vec![Position::Empty; 10];
    kits[0] = Position::Cell(Box::new(Cell {
        top: TopBox::Picture(picture(KIT)),
        ..cell("GK", "Kits/g1", Vec::new())
    }));
    kits[6] = Position::Cell(Box::new(cell("K6", "Kits/p6", Vec::new())));
    Row {
        key: "co Midcup Map".to_owned(),
        label: Cell {
            open: Some(Open::Folder(PathBuf::from("exports/co Midcup Map"))),
            top: TopBox::Logo(Some(picture(LOGO))),
            ..cell("/co/", "co Midcup Map", vec![orphaned])
        },
        id: Some(IdCell::Known("714".to_owned())),
        body: RowBody::Lines(vec![Line {
            name: None,
            groups: vec![players, vec![Position::Cell(Box::new(portraits))], kits],
        }]),
        actions: Vec::new(),
        choice: None,
        tick: None,
        off: false,
        log_lines,
    }
}

/// /a/'s row: a clean label alone, no log lines, no logo.
fn a_row() -> Row {
    Row {
        key: "a Midcup Grid".to_owned(),
        label: Cell {
            top: TopBox::Logo(None),
            ..cell("/a/", "a Midcup Grid", Vec::new())
        },
        id: Some(IdCell::Known("702".to_owned())),
        body: RowBody::Lines(Vec::new()),
        actions: Vec::new(),
        choice: None,
        tick: None,
        off: false,
        log_lines: Vec::new(),
    }
}

/// /co/'s row with one cell, player 07's, whose Open folder selects the archive
/// `co Midcup Map.zip` in the exports folder: an export packed in an archive has
/// no folder of its own on disk.
fn archive_row() -> Row {
    let mut players = vec![Position::Empty; 23];
    players[6] = Position::Cell(Box::new(Cell {
        open: Some(Open::Select(PathBuf::from("exports/co Midcup Map.zip"))),
        ..cell("07", "co Midcup Map.zip", Vec::new())
    }));
    Row {
        key: "co Midcup Map".to_owned(),
        label: Cell {
            top: TopBox::Logo(None),
            ..cell("/co/", "co Midcup Map", Vec::new())
        },
        body: RowBody::Lines(vec![Line {
            name: None,
            groups: vec![players, vec![Position::Empty], vec![Position::Empty; 10]],
        }]),
        ..a_row()
    }
}

/// The grid of /co/ and /a/ in a headless window, its detail window's state kept from
/// frame to frame.
struct Scene {
    window: Headless,
    detail: Detail,
    rows: Vec<Row>,
    catalog: Vec<CatalogRow>,
    /// The textures the window's pictures get, uploaded to the window's context.
    textures: HashMap<PictureFile, egui::TextureHandle>,
    /// Every picture the window asked for, in the order it asked.
    asked: Vec<PictureFile>,
    /// The cell the tool's log line under the pointer stands for, handed to `point_at`
    /// before each frame.
    pointing: Option<CellKey>,
    /// The rows being checked, handed to `show` each frame.
    checking: Checking<'static>,
    /// Whether a run is in flight, handed to `show` each frame.
    running: bool,
    /// The button each finding gets, none unless a test gives one.
    fixes: fn(&Row, &Message) -> Option<FixButton>,
    /// What the cells are coloured by, handed to `show` each frame.
    colouring: Colouring,
    /// A modal drawn over the grid (a tool's dialog). `modal_closed` holds whether its
    /// `should_close` has fired.
    modal: bool,
    modal_closed: bool,
    /// A button drawn before the grid, opening its `egui::Popup::menu` on a click (the
    /// Compiler toolbar's Compile mode menu draws before the grid too).
    menu: bool,
    /// The key of the row whose label's menu reads as open, if one does.
    label_menu_of: Option<&'static str>,
    /// The labels the last frame asked a menu for: each row's key and the label's rectangle.
    labels: Vec<(String, Rect)>,
    /// Points the grid's right edge stands inside the screen's right, as a view centred in a
    /// wider pane leaves it; 0 unless a test narrows the grid.
    right_margin: f32,
    /// An `egui::Window` drawn over `rect` every frame (the Help window over the detail
    /// window). `help_clicked` holds whether its button has taken a click; `help_text` is
    /// its text box's text (the Help window's search box).
    help: Option<Rect>,
    help_clicked: bool,
    help_text: String,
    /// The columns the grid is drawn with, the Compiler's unless a test swaps
    /// them for another look.
    columns: Columns,
}

impl Scene {
    fn new() -> Scene {
        let window = Headless::new();
        let textures = pictures()
            .into_iter()
            .map(|(path, size)| {
                let image = egui::ColorImage::filled(size, egui::Color32::WHITE);
                let texture = window
                    .ctx
                    .load_texture(&path, image, egui::TextureOptions::LINEAR);
                (picture(&path), texture)
            })
            .collect();
        Scene {
            window,
            detail: Detail::default(),
            rows: vec![co_row(), a_row()],
            catalog: catalog(),
            textures,
            asked: Vec::new(),
            pointing: None,
            checking: Checking::NoRow,
            running: false,
            fixes: |_, _| None,
            colouring: Colouring::Status,
            modal: false,
            modal_closed: false,
            menu: false,
            label_menu_of: None,
            labels: Vec::new(),
            right_margin: 0.0,
            help: None,
            help_clicked: false,
            help_text: String::new(),
            columns: COLUMNS,
        }
    }

    /// One frame with `events`; what the grid returned and what it drew.
    fn frame(&mut self, events: Vec<egui::Event>) -> (GridResponse, Drawn) {
        let Scene {
            window,
            detail,
            rows,
            catalog,
            textures,
            asked,
            pointing,
            checking,
            running,
            fixes,
            colouring,
            modal,
            modal_closed,
            menu,
            label_menu_of,
            labels,
            right_margin,
            help,
            help_clicked,
            help_text,
            columns,
        } = self;
        detail.point_at(pointing.clone());
        let mut pictures = |file: &PictureFile| {
            asked.push(file.clone());
            textures.get(file).cloned()
        };
        labels.clear();
        let mut label_menu = |row: &Row, label: &egui::Response| {
            labels.push((row.key.clone(), label.rect));
            *label_menu_of == Some(row.key.as_str())
        };
        let mut sources = Sources {
            catalog,
            pictures: &mut pictures,
            label_menu: &mut label_menu,
            fixes,
        };
        window.frame_with(events, |ui| {
            if *menu {
                let button = ui.button("Menu");
                egui::Popup::menu(&button).show(|ui| {
                    ui.label("An entry");
                });
            }
            // The grid's room: what the frame has left, less `right_margin` at its
            // right when a test narrows it.
            let right = ui.available_rect_before_wrap().right() - *right_margin;
            let room = ui.available_rect_before_wrap().with_max_x(right);
            let response = ui
                .scope_builder(egui::UiBuilder::new().max_rect(room), |ui| {
                    show(
                        ui,
                        "grid",
                        columns,
                        rows,
                        crate::Painting {
                            checking: *checking,
                            running: *running,
                            colouring: *colouring,
                            ..Default::default()
                        },
                        detail,
                        &mut sources,
                    )
                })
                .inner;
            if *modal {
                *modal_closed |= egui::Modal::new(egui::Id::unique("modal"))
                    .show(ui.ctx(), |ui| {
                        ui.label("A dialog.");
                    })
                    .should_close();
            }
            if let Some(rect) = help {
                let help = egui::Window::new("Help").fixed_rect(*rect);
                *help_clicked |= studio_core::widgets::show_window(ui.ctx(), help, |ui| {
                    ui.add(egui::TextEdit::singleline(help_text));
                    ui.button("Its button").clicked()
                })
                .and_then(|inner| inner.inner)
                .unwrap_or(false);
            }
            response
        })
    }

    /// A frame with no input.
    fn idle(&mut self) -> Drawn {
        self.frame(Vec::new()).1
    }

    /// The pointer moved to `pos`.
    fn hover(&mut self, pos: Pos2) -> Drawn {
        self.frame(vec![egui::Event::PointerMoved(pos)]).1
    }

    /// `seconds` pass before the next frame.
    fn wait(&mut self, seconds: f64) {
        self.window.time += seconds;
    }

    /// Two frames with no input, the second's drawing: the first window a session opens
    /// is laid out unseen on its first frame, since egui sizes a new area before showing
    /// it.
    fn settled(&mut self) -> Drawn {
        self.idle();
        self.idle()
    }

    /// A click at `pos`, apart from any click before it: what the release's frame
    /// returned, and what `settled` drew after it.
    fn click(&mut self, pos: Pos2) -> (GridResponse, Drawn) {
        self.wait(APART);
        // A layer that just turned interactable is click-through until a frame has
        // drawn it that way; a real wait renders the repaints asked for.
        self.idle();
        self.frame(press(pos));
        let (response, _) = self.frame(release(pos));
        (response, self.settled())
    }

    /// The pointer drags what stands at `from` by `by`, apart from any click before it; what
    /// `settled` drew after it.
    fn drag(&mut self, from: Pos2, by: Vec2) -> Drawn {
        self.wait(APART);
        self.idle();
        self.frame(press(from));
        self.hover(from + by / 2.0);
        self.hover(from + by);
        self.frame(release(from + by));
        self.settled()
    }

    /// A double-click at `pos`; what its second release's frame returned.
    fn double_click(&mut self, pos: Pos2) -> GridResponse {
        self.click(pos);
        self.frame(press(pos));
        self.frame(release(pos)).0
    }

    /// The key went down.
    fn key(&mut self, key: Key) -> Drawn {
        let event = egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![event]).1
    }
}

/// Where the scene's cells, and a spot of empty grid, stand on screen.
struct Spots {
    label: Pos2,
    one: Pos2,
    three: Pos2,
    portraits: Pos2,
    k6: Pos2,
    /// Position 02, a faint empty square.
    empty: Pos2,
}

fn spots(drawn: &Drawn) -> Spots {
    let one = drawn.one("01").center();
    let three = drawn.one("03").center();
    Spots {
        label: drawn.one("/co/").center(),
        one,
        three,
        portraits: drawn.one("2/2").center(),
        k6: drawn.one("K6").center(),
        empty: pos2((one.x + three.x) / 2.0, one.y),
    }
}

/// Whether the window is open, titled `title`.
fn shows(drawn: &Drawn, title: &str) -> bool {
    !drawn.all(title).is_empty()
}

/// Whether any detail window is open: a cell's, whose title is its team and more, or a
/// label's, whose place is its export's name (its title reads as the label does).
fn any_window(drawn: &Drawn) -> bool {
    drawn
        .nodes
        .iter()
        .filter_map(|node| node.value().or(node.label()))
        .any(|text| {
            text.starts_with("/co/ ")
                || text.starts_with("/a/ ")
                || text == "co Midcup Map"
                || text == "a Midcup Grid"
        })
}

/// The centre of the pin badge's disc and its index in the frame's shapes, if one
/// is painted: the index is the disc's clip's.
fn badge(drawn: &Drawn) -> Option<(usize, Pos2)> {
    drawn
        .shapes
        .iter()
        .enumerate()
        .find_map(|(index, shape)| match shape {
            Shape::Circle(circle) if circle.radius == BADGE_RADIUS => Some((index, circle.center)),
            _ => None,
        })
}

/// The `severity` label on `code`'s line in the open window: the cell's state line can
/// read the same severity, so the label is picked out by standing beside the code.
fn severity_label(drawn: &Drawn, severity: &str, code: Rect) -> Rect {
    drawn
        .all(severity)
        .into_iter()
        .find(|rect| rect.center().y == code.center().y)
        .expect("the severity label on the code's line")
}

#[test]
fn a_rows_log_lines_are_its_findings_once_each_acting_for_their_first_cell() {
    // K6 holds player 03's Error too, as a referee folder backing two slots does: the
    // Error is one line, acting for player 03, the first cell holding it.
    let mut row = co_row();
    let RowBody::Lines(lines) = &mut row.body else {
        panic!("/co/'s row has lines")
    };
    let Position::Cell(player_03) = &lines[0].groups[0][2] else {
        panic!("player 03 holds a cell")
    };
    let fpc = player_03.messages[1].clone();
    let Position::Cell(k6) = &mut lines[0].groups[2][6] else {
        panic!("K6 holds a cell")
    };
    k6.messages.push(fpc);

    let (log, cells) = row_log_lines(&row);
    let texts: Vec<String> = log.iter().map(LogLine::text).collect();
    assert_eq!(
        texts, row.log_lines,
        "the label's finding, then player 03's two"
    );
    let player_03 = Place::Position {
        line: 0,
        group: 0,
        index: 2,
    };
    let places: Vec<Place> = cells.iter().map(|cell| cell.place).collect();
    assert_eq!(places, [Place::Label, player_03, player_03]);
    assert!(cells.iter().all(|cell| cell.row == row.key));
}

#[test]
fn a_member_is_sent_every_line_once_one_is_a_warning_or_worse() {
    let line = |severity| {
        let scope = folder("Players/03 - B");
        LogLine::finding(Some("/co/"), &finding("fpc_conflict", severity, scope, &[]))
    };
    let cases: [(&[Severity], bool); 4] = [
        (&[], false),
        (&[Severity::Info], false),
        (&[Severity::Info, Severity::Warning], true),
        (&[Severity::Error], true),
    ];
    for (severities, sent) in cases {
        let lines: Vec<LogLine> = severities.iter().map(|&severity| line(severity)).collect();
        let all: Vec<String> = lines.iter().map(LogLine::text).collect();
        let expected = if sent { all } else { Vec::new() };
        assert_eq!(lines_to_send(&lines), expected, "{severities:?}");
    }
}

// TC-GUI-09
#[test]
fn a_resting_pointer_opens_the_cells_window_after_the_delay_and_it_follows_at_once() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    // A window opened and closed first: the first one a session opens is unseen on its
    // first frame, which would pass "not at once" whatever the delay.
    scene.hover(at.one);
    scene.wait(HOVER_DELAY);
    assert!(
        shows(&scene.settled(), "/co/ 01"),
        "premise: a window opened"
    );
    scene.hover(at.empty);
    scene.wait(TOOLTIP_GRACE);
    scene.idle();
    assert_eq!(scene.idle().repaint_delay, Duration::MAX, "premise: idle");

    assert!(!shows(&scene.hover(at.three), "/co/ 03"), "not at once");
    // egui paints the frame after an input at once: the delay's ask shows on the next.
    scene.idle();
    let drawn = scene.idle();
    assert!(
        drawn.repaint_delay > Duration::ZERO
            && drawn.repaint_delay <= Duration::from_secs_f64(HOVER_DELAY),
        "a repaint when the delay ends: {:?}",
        drawn.repaint_delay
    );
    // Three frames of a 60th of a second have passed since the hover: 0.1 s with this.
    scene.wait(0.05);
    assert!(!shows(&scene.idle(), "/co/ 03"), "not before the delay");
    scene.wait(0.05);
    let drawn = scene.idle();
    assert!(shows(&drawn, "/co/ 03"), "after the delay");
    assert_eq!(
        drawn.all("Players/03 - B").len(),
        3,
        "the place, and each finding's"
    );
    let error = drawn.one("fpc_conflict");
    let info = drawn.one("fmdl_weights_not_normalized");
    assert!(error.top() < info.top(), "the Error over the Info");
    drawn.one("file=boots.fmdl, count=1662");
    let when = drawn.one("A player folder holds both fpc_on and fpc_off.");
    let effect = drawn.one("The folder is left out. Keep one marker.");
    assert!(error.top() < when.top(), "the code over its When");
    assert!(when.top() < effect.top(), "the When over its Effect");
    assert!(
        effect.top() < info.top(),
        "a finding's texts under its code"
    );
    assert!(drawn.all("No findings.").is_empty());

    // Straight onto 01: its window at once.
    let drawn = scene.hover(at.one);
    assert!(shows(&drawn, "/co/ 01") && !shows(&drawn, "/co/ 03"));
    drawn.one("No findings.");
    // Onto the empty grid: closed.
    assert!(!any_window(&scene.hover(at.empty)));
    // Back onto a cell soon after: at once, the window having just closed.
    assert!(shows(&scene.hover(at.three), "/co/ 03"));
    // Later: the delay again.
    scene.hover(at.empty);
    scene.wait(TOOLTIP_GRACE + 0.1);
    assert!(!shows(&scene.hover(at.three), "/co/ 03"));
}

/// A scene of /co/ dropped whole: the label holds `team_name_unknown`, a `DropExport`
/// finding, and every player cell is blocked; 05 holds the same code (a finding two
/// cells can share, as a referee folder backing two slots does) and, when
/// `two_causes`, 03's is `duplicate_aesthetics_export`, a second dropping finding
/// that sits on the cell.
fn blocked_scene(two_causes: bool) -> Scene {
    let dropped = |code: &'static str, scope: Scope| {
        disposed(
            finding(code, Severity::Error, scope, &[]),
            Disposition::DropExport,
        )
    };
    let mut players = vec![Position::Empty; 23];
    players[0] = Position::Cell(Box::new(Cell {
        state: CellState::Blocked,
        ..cell("01", "Players/01 - A", Vec::new())
    }));
    players[2] = Position::Cell(Box::new(Cell {
        state: CellState::Blocked,
        ..cell(
            "03",
            "Players/03 - B",
            if two_causes {
                vec![dropped(
                    "duplicate_aesthetics_export",
                    folder("Players/03 - B"),
                )]
            } else {
                Vec::new()
            },
        )
    }));
    players[4] = Position::Cell(Box::new(Cell {
        state: CellState::Blocked,
        ..cell(
            "05",
            "Players/05 - C",
            vec![dropped("team_name_unknown", folder("Players/05 - C"))],
        )
    }));
    let mut scene = Scene::new();
    scene.rows = vec![Row {
        key: "co Midcup Map".to_owned(),
        label: Cell {
            top: TopBox::Logo(None),
            ..cell(
                "/co/",
                "co Midcup Map",
                // `export_identified` keeps its export: the line names only the
                // findings that drop it.
                vec![
                    finding(
                        "export_identified",
                        Severity::Info,
                        Scope::Export {
                            export_id: ExportId(1),
                        },
                        &[],
                    ),
                    dropped(
                        "team_name_unknown",
                        Scope::Export {
                            export_id: ExportId(1),
                        },
                    ),
                ],
            )
        },
        id: Some(IdCell::Missing { tooltip: None }),
        body: RowBody::Lines(vec![Line {
            name: None,
            groups: vec![players, vec![Position::Empty], vec![Position::Empty; 10]],
        }]),
        actions: Vec::new(),
        choice: None,
        tick: None,
        off: false,
        log_lines: Vec::new(),
    }];
    scene
}

/// Whether an open window gives the blocked line's words.
fn names_a_cause(drawn: &Drawn) -> bool {
    drawn
        .nodes
        .iter()
        .filter_map(|node| node.value().or(node.label()))
        .any(|text| text.starts_with("Blocked:"))
}

// TC-GUI-09
#[test]
fn a_blocked_cells_window_names_the_exports_cause() {
    let mut scene = blocked_scene(false);
    let drawn = scene.idle();
    let (one, label) = (drawn.one("01").center(), drawn.one("/co/").center());

    // The dropping finding sits on the label; a blocked cell's window names it under
    // the state line, the code once though 05's finding repeats it.
    let (_, drawn) = scene.click(one);
    let state = drawn.one("Blocked");
    let cause = drawn.one("Blocked: this export is skipped (team_name_unknown)");
    assert!(
        cause.top() > state.top(),
        "{cause:?} under the state line {state:?}"
    );
    drawn.one("No findings.");

    // The label is not blocked: its window shows no such line.
    let (_, drawn) = scene.click(label);
    assert!(
        shows(&drawn, "co Midcup Map"),
        "premise: the label's window"
    );
    assert!(
        !names_a_cause(&drawn),
        "no blocked line in the label's window"
    );

    // A second dropping finding on a cell joins the line, the label's code first.
    let mut scene = blocked_scene(true);
    let three = scene.idle().one("03").center();
    let (_, drawn) = scene.click(three);
    drawn.one("Blocked: this export is skipped (team_name_unknown, duplicate_aesthetics_export)");
}

#[test]
fn a_look_with_no_words_for_the_cause_leaves_its_line_out() {
    let words = StateWords {
        blocked_by: None,
        ..StateWords::CHECK
    };
    let mut scene = blocked_scene(false);
    with_look(&mut scene, words, true, OpenButton::CellFolder);
    let one = scene.idle().one("01").center();
    let (_, drawn) = scene.click(one);
    drawn.one("Blocked");
    assert!(!names_a_cause(&drawn), "the state's word alone");
}

// A row that is a message has no cell to say why its label is red, so the label's window says
// it, unless a finding there does. A question in the warning colour is the row's alone.
#[test]
fn a_red_label_s_window_gives_its_row_s_message_when_no_finding_does() {
    let message = |text: &str, tone| RowMessage {
        text: text.to_owned(),
        tone,
        buttons: Vec::new(),
    };
    let (why, question) = ("The save holds no team named /a/", "Reassign the ID?");
    let second = "Old export format";
    let mut scene = Scene::new();
    let body = vec![
        message(why, Tone::Error),
        message(question, Tone::Warning),
        message(second, Tone::Error),
    ];
    let mut row = Row {
        body: RowBody::Messages(body),
        ..a_row()
    };
    row.label.outline = Some(Outline::Error);
    scene.rows = vec![row];
    let label = scene.idle().one("/a/").center();
    let (_, drawn) = scene.click(label);
    assert!(shows(&drawn, "/a/"), "premise: the label's window");
    let state = drawn.one("Error");
    let [_, said] = drawn.all(why)[..] else {
        panic!("the row's and the window's: {:?}", drawn.all(why))
    };
    assert!(
        said.top() >= state.bottom(),
        "{said:?} under the state {state:?}"
    );
    let colors: Vec<egui::Color32> = drawn
        .shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Text(text) if text.galley.text() == why => {
                Some(text.galley.job.sections[0].format.color)
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        colors,
        [dark().error_fg_color; 2],
        "the row's, the window's"
    );
    assert!(
        drawn.one("No findings.").top() >= said.bottom(),
        "the findings' line stays, under it"
    );
    assert_eq!(drawn.all(question).len(), 1, "the row's alone");
    assert_eq!(drawn.all(second).len(), 2, "the row's and the window's");

    let code = finding("team_name_unknown", Severity::Error, folder("a"), &[]);
    scene.rows[0].label.messages = vec![code];
    let drawn = scene.idle();
    drawn.one("team_name_unknown");
    assert_eq!(drawn.all(why).len(), 1, "the finding says it there");
}

// TC-GUI-40
#[test]
fn the_windows_of_a_row_that_is_off_say_so_and_name_no_blocking_code() {
    for checking in [Checking::NoRow, Checking::EveryRow] {
        let mut scene = blocked_scene(false);
        scene.rows[0].off = true;
        scene.checking = checking;
        let grid = scene.idle();
        for cell in ["01", "/co/"] {
            let (_, drawn) = scene.click(grid.one(cell).center());
            drawn.one("Off: not compiled");
            for text in ["Blocked", "Checked", "Checking"] {
                assert!(drawn.all(text).is_empty(), "{cell}: {text}, {checking:?}");
            }
            let causes = drawn
                .nodes
                .iter()
                .filter_map(|node| node.value().or(node.label()))
                .filter(|text| text.starts_with("Blocked:"))
                .count();
            assert_eq!(causes, 0, "{cell}: no cause, checking {checking:?}");
        }
    }
}

// TC-GUI-09
#[test]
fn the_window_of_a_cell_alone_in_its_group_is_named_by_the_group() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    scene.click(at.portraits);
    let drawn = scene.idle();
    assert!(shows(&drawn, "/co/ portraits"));
    drawn.one("Portraits in the player folders");
    drawn.one("Checked");
}

/// The keys a check of `co_row` alone reads, and one of `a_row` alone.
static CO_ROW: LazyLock<BTreeSet<String>> = LazyLock::new(|| BTreeSet::from([co_row().key]));
static A_ROW: LazyLock<BTreeSet<String>> = LazyLock::new(|| BTreeSet::from([a_row().key]));

// TC-GUI-09
#[test]
fn the_window_reads_checking_while_a_check_runs() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    scene.click(at.portraits);
    let drawn = scene.idle();
    assert!(shows(&drawn, "/co/ portraits"), "premise: pinned");
    let inside = |drawn: &Drawn, text: &str| {
        let window = window_rect(drawn);
        drawn
            .all(text)
            .into_iter()
            .filter(|rect| window.contains(rect.center()))
            .count()
    };
    assert_eq!(inside(&drawn, "Checked"), 1, "the state line reads Checked");

    for (checking, reads) in [
        (Checking::EveryRow, "Checking"),
        (Checking::Rows(&CO_ROW), "Checking"),
        (Checking::Rows(&A_ROW), "Checked"),
    ] {
        scene.checking = checking;
        let drawn = scene.idle();
        for text in ["Checking", "Checked"] {
            let expected = usize::from(text == reads);
            assert_eq!(inside(&drawn, text), expected, "{text}, {checking:?}");
        }
    }

    scene.checking = Checking::NoRow;
    let drawn = scene.idle();
    assert_eq!(inside(&drawn, "Checked"), 1, "Checked back");
    assert_eq!(inside(&drawn, "Checking"), 0);
}

// TC-GUI-09
#[test]
fn the_window_reads_a_run_s_outcome_while_a_check_runs() {
    let mut scene = Scene::new();
    scene.rows[0].label.state = CellState::Done;
    let at = spots(&scene.idle());
    scene.click(at.label);
    scene.checking = Checking::EveryRow;
    let drawn = scene.idle();
    let window = window_rect(&drawn);
    let inside = |text: &str| {
        drawn
            .all(text)
            .into_iter()
            .filter(|rect| window.contains(rect.center()))
            .count()
    };
    assert_eq!(inside("Done"), 1, "the state line reads the run's outcome");
    assert_eq!(inside("Checking"), 0);
}

// TC-GUI-09
#[test]
fn a_cell_under_the_unpinned_window_can_be_hovered() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    scene.hover(at.three);
    scene.wait(HOVER_DELAY);
    let drawn = scene.settled();
    let window = drawn.one("/co/ 03");
    assert!(
        window.left() < at.k6.x && window.top() < at.k6.y,
        "premise: the window covers K6"
    );
    assert!(shows(&scene.hover(at.k6), "/co/ K6"));
}

// TC-GUI-24
#[test]
fn a_click_pins_the_window_and_another_click_pins_another_cell() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    let (_, drawn) = scene.click(at.three);
    assert!(shows(&drawn, "/co/ 03"), "open with the click");
    let three = drawn.one("03");
    assert_eq!(
        badge(&drawn).map(|(_, centre)| centre),
        Some(pos2(three.right() - 2.0, three.top() + 2.0))
    );
    drawn.one(PIN);

    scene.hover(at.one);
    scene.wait(APART);
    let drawn = scene.idle();
    assert!(shows(&drawn, "/co/ 03") && !shows(&drawn, "/co/ 01"));

    let (_, drawn) = scene.click(at.one);
    assert!(shows(&drawn, "/co/ 01") && !shows(&drawn, "/co/ 03"));
    let one = drawn.one("01");
    assert_eq!(
        badge(&drawn).map(|(_, centre)| centre),
        Some(pos2(one.right() - 2.0, one.top() + 2.0))
    );
}

// TC-GUI-24
#[test]
fn a_label_s_pin_stands_inside_its_corner() {
    let mut scene = Scene::new();
    // Read before the window opens, whose title reads the same.
    let label = scene.idle().one("/co/");
    let (_, drawn) = scene.click(label.center());
    assert_eq!(
        badge(&drawn).map(|(_, centre)| centre),
        Some(pos2(label.right() - 8.0, label.top() + 8.0))
    );
}

// The title bar's Unpin button paints PIN too: the badge's is the run inside its disc.
// TC-GUI-24
#[test]
fn the_pin_glyph_is_painted_on_the_pinned_cells_badge() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    let (_, drawn) = scene.click(at.three);
    let (_, centre) = badge(&drawn).expect("the badge painted");
    let disc = Rect::from_center_size(centre, Vec2::splat(2.0 * BADGE_RADIUS));
    let on_badge = drawn.shapes.iter().any(|shape| {
        matches!(
            shape,
            Shape::Text(text) if text.galley.text() == PIN && disc.contains(text.pos)
        )
    });
    assert!(
        on_badge,
        "PIN painted inside the badge's disc at {centre:?}"
    );
}

// TC-GUI-24
#[test]
fn the_pinned_cell_the_window_s_pin_or_the_empty_grid_unpins() {
    for unpin in ["the cell", "the pin", "the empty grid"] {
        let mut scene = Scene::new();
        let at = spots(&scene.idle());
        let (_, drawn) = scene.click(at.three);
        let pin = drawn.one(PIN).center();
        let spot = match unpin {
            "the cell" => at.three,
            "the pin" => pin,
            _ => at.empty,
        };
        let (_, drawn) = scene.click(spot);
        assert!(!shows(&drawn, "/co/ 03"), "{unpin}: closed");
        assert_eq!(badge(&drawn), None, "{unpin}: no pin");
    }
}

// TC-GUI-24
#[test]
fn a_cell_a_click_unpinned_opens_nothing_until_the_pointer_has_left_it() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    scene.click(at.three);
    scene.click(at.three);
    scene.wait(APART);
    assert!(!shows(&scene.idle(), "/co/ 03"), "the pointer rests on it");
    scene.hover(at.empty);
    scene.hover(at.three);
    scene.wait(HOVER_DELAY);
    assert!(shows(&scene.settled(), "/co/ 03"), "back after leaving it");
}

// TC-GUI-24
#[test]
fn esc_closes_the_window_pinned_or_not_as_an_unpinning_click_does() {
    for pinned in [false, true] {
        let mut scene = Scene::new();
        let at = spots(&scene.idle());
        if pinned {
            scene.click(at.three);
        } else {
            scene.hover(at.three);
            scene.wait(HOVER_DELAY);
        }
        assert!(
            shows(&scene.settled(), "/co/ 03"),
            "premise: open, pinned {pinned}"
        );
        assert!(
            !shows(&scene.key(Key::Escape), "/co/ 03"),
            "pinned {pinned}"
        );
        scene.wait(APART);
        assert!(!shows(&scene.idle(), "/co/ 03"), "muted, pinned {pinned}");
    }
}

// TC-GUI-24
#[test]
fn esc_reaches_a_modal_over_the_pinned_window_and_the_window_stays() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    scene.click(at.three);
    scene.modal = true;
    // The modal's layer registers with the frame that draws it; Esc comes a frame later.
    scene.idle();
    scene.key(Key::Escape);
    assert!(scene.modal_closed, "the modal read Esc");
    assert!(shows(&scene.idle(), "/co/ 03"), "still pinned under it");
    scene.modal = false;
    // Its layer is gone from the frame after the modal's last one.
    scene.idle();
    scene.key(Key::Escape);
    assert!(
        !any_window(&scene.idle()),
        "the next Esc reaches the window"
    );
}

// A menu drawn before the grid closes on the same Esc the grid reads: egui has already
// taken the popup out of its open state by then, so the grid's cover check reads the
// last frame's.
// TC-GUI-24
#[test]
fn esc_reaches_a_menu_drawn_before_the_grid_and_the_window_stays() {
    let mut scene = Scene::new();
    // The button takes room over the grid, so the spots come from a frame with it drawn.
    scene.menu = true;
    let at = spots(&scene.idle());
    scene.click(at.three);
    let menu = scene.idle().one("Menu").center();
    let (_, drawn) = scene.click(menu);
    assert!(shows(&drawn, "An entry"), "premise: the menu is open");
    assert!(shows(&drawn, "/co/ 03"), "premise: still pinned under it");

    scene.key(Key::Escape);
    let drawn = scene.idle();
    assert!(!shows(&drawn, "An entry"), "premise: the menu read Esc");
    assert!(shows(&drawn, "/co/ 03"), "the window stays pinned");
    scene.key(Key::Escape);
    assert!(
        !any_window(&scene.idle()),
        "the next Esc reaches the window"
    );
}

/// The help window's text box's centre: the frame's one `TextInput` node (the
/// scene's Help window holds the search box and a button).
fn text_input(drawn: &Drawn) -> Pos2 {
    let found: Vec<_> = drawn
        .nodes
        .iter()
        .filter(|node| node.role() == egui::accesskit::Role::TextInput)
        .collect();
    assert_eq!(found.len(), 1, "one text input");
    let bounds = found[0].bounds().expect("a node has bounds");
    pos2(
        ((bounds.x0 + bounds.x1) / 2.0) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    )
}

// A focused text box takes Esc first, as a modal does: egui drops the help
// window's search box's focus on it, and the pinned window under it stays.
// Once the box is unfocused, the next Esc reaches the window.
// TC-GUI-24
#[test]
fn esc_in_the_help_windows_text_box_defocuses_it_and_the_window_stays() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    let (_, drawn) = scene.click(at.three);
    scene.help = Some(window_rect(&drawn));
    let box_at = text_input(&scene.settled());
    scene.click(box_at);
    assert!(
        scene.window.ctx.text_edit_focused(),
        "premise: the click focused the box"
    );

    scene.key(Key::Escape);
    assert!(shows(&scene.idle(), "/co/ 03"), "the window stays pinned");
    assert!(
        !scene.window.ctx.text_edit_focused(),
        "the box lost focus to Esc"
    );
    scene.key(Key::Escape);
    assert!(
        !any_window(&scene.idle()),
        "the next Esc reaches the window"
    );
}

/// The detail window's painted rect: the one panel-fill rectangle of its width.
fn window_rect(drawn: &Drawn) -> Rect {
    window_rect_filled(drawn, dark().panel_fill)
}

/// `window_rect` against `fill`, for a caller that reads the theme's fill once.
fn window_rect_filled(drawn: &Drawn, fill: Color32) -> Rect {
    fn rects(shape: &Shape, into: &mut Vec<(Rect, Color32)>) {
        match shape {
            Shape::Rect(shape) => into.push((shape.rect, shape.fill)),
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| rects(shape, into)),
            _ => {}
        }
    }
    let mut all = Vec::new();
    for shape in &drawn.shapes {
        rects(shape, &mut all);
    }
    let found: Vec<Rect> = all
        .into_iter()
        .filter(|(rect, colour)| {
            *colour == fill && rect.width() > WIDTH - 5.0 && rect.width() < WIDTH + 20.0
        })
        .map(|(rect, _)| rect)
        .collect();
    assert_eq!(found.len(), 1, "one window rect: {found:?}");
    found[0]
}

/// `spot` rested on opens nothing once a window closed over it; the pointer leaving it
/// and coming back opens `title`'s window as usual.
fn resting_where_a_window_closed_opens_nothing(
    scene: &mut Scene,
    at: &Spots,
    spot: Pos2,
    title: &str,
) {
    scene.wait(HOVER_DELAY);
    assert!(!any_window(&scene.settled()), "resting on {spot:?}");
    scene.hover(at.empty);
    scene.hover(spot);
    scene.wait(HOVER_DELAY);
    assert!(shows(&scene.settled(), title), "back on {spot:?}");
}

// TC-GUI-24
#[test]
fn esc_on_a_pinned_window_over_the_pointer_opens_nothing_until_the_pointer_leaves() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    let (_, drawn) = scene.click(at.three);
    assert!(
        window_rect(&drawn).contains(at.k6),
        "premise: the window covers K6"
    );
    // The pointer rests on the window, over K6, while Esc closes it.
    scene.hover(at.k6);
    scene.key(Key::Escape);
    assert!(!any_window(&scene.idle()), "premise: closed");
    resting_where_a_window_closed_opens_nothing(&mut scene, &at, at.k6, "/co/ K6");
}

// TC-GUI-24
#[test]
fn the_pin_of_a_pinned_window_over_the_pointer_opens_nothing_until_the_pointer_leaves() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    scene.click(at.three);
    scene.wait(APART);
    let drawn = scene.idle();
    let bar = drawn.one("/co/ 03").center();
    // The window dragged by its title bar until its pin rests on K6.
    let delta = at.k6 - drawn.one(PIN).center();
    let drawn = scene.drag(bar, delta);
    let pin = drawn.one(PIN).center();
    assert!(
        window_rect(&drawn).contains(pin) && drawn.one("K6").contains(pin),
        "premise: the pin rests on the window, over K6"
    );
    let (_, drawn) = scene.click(pin);
    assert!(!any_window(&drawn), "premise: closed");
    resting_where_a_window_closed_opens_nothing(&mut scene, &at, pin, "/co/ K6");
}

// The window stands over a line of the log, which acts for K6 once nothing covers it.
// TC-GUI-24
#[test]
fn a_window_closed_over_a_log_line_opens_nothing_until_the_pointer_leaves_the_line() {
    for by_pin in [false, true] {
        let mut scene = Scene::new();
        let at = spots(&scene.idle());
        let (_, drawn) = scene.click(at.three);
        let spot = if by_pin {
            drawn.one(PIN).center()
        } else {
            window_rect(&drawn).center()
        };
        scene.hover(spot);
        if by_pin {
            scene.click(spot);
        } else {
            scene.key(Key::Escape);
        }
        scene.pointing = Some(co(K6));
        assert!(!any_window(&scene.idle()), "premise: closed");
        scene.wait(HOVER_DELAY);
        assert!(!any_window(&scene.settled()), "by its pin: {by_pin}");

        scene.pointing = None;
        scene.hover(at.empty);
        scene.pointing = Some(co(K6));
        scene.hover(spot);
        scene.wait(HOVER_DELAY);
        assert!(shows(&scene.settled(), "/co/ K6"), "back on the line");
    }
}

// TC-GUI-24
#[test]
fn a_double_click_opens_the_cell_s_folder_and_leaves_the_pin_as_it_was() {
    let folder = Some(Open::Folder(PathBuf::from(
        "exports/co Midcup Map/Players/03 - B",
    )));
    // Nothing pinned before, or 01: the double-click's first click pins 03 either way.
    for pinned_before in [None, Some("/co/ 01")] {
        let mut scene = Scene::new();
        let at = spots(&scene.idle());
        if pinned_before.is_some() {
            scene.click(at.one);
        }
        assert_eq!(scene.double_click(at.three).open, folder);
        scene.wait(APART);
        let drawn = scene.idle();
        assert!(!shows(&drawn, "/co/ 03"), "{pinned_before:?}");
        if let Some(title) = pinned_before {
            assert!(shows(&drawn, title));
        }
    }
}

// TC-GUI-24
#[test]
fn a_double_click_on_a_cell_the_pinned_window_covers_opens_its_folder() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    // The double-click's first click pins K6: the window opens over the cell at its
    // first place, and the second click must reach the cell through it.
    let (_, drawn) = scene.click(at.k6);
    assert!(
        window_rect(&drawn).contains(at.k6),
        "premise: the window covers K6"
    );
    scene.frame(press(at.k6));
    let response = scene.frame(release(at.k6)).0;
    let folder = PathBuf::from("exports/co Midcup Map/Kits/p6");
    assert_eq!(response.open, Some(Open::Folder(folder)));
    scene.wait(APART);
    let drawn = scene.idle();
    assert_eq!(badge(&drawn), None, "the pin is as it was");
    assert!(!shows(&drawn, "/co/ K6"), "closed as it was");
}

// The pinning click holds the window back from the pointer for egui's double-click
// delay; the hold's end is what the repaint is asked for.
#[test]
fn the_window_asks_a_repaint_for_when_the_pinning_click_s_hold_ends() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    let (_, mut drawn) = scene.click(at.three);
    // The frames around the click carry egui's own immediate repaints (the window first
    // drawn, the scroll bars shown and hidden again), which mask a delayed ask in the
    // frame's delay: the hold's is what is left once they have settled, well inside the
    // delay.
    for _ in 0..10 {
        if drawn.repaint_delay != Duration::ZERO {
            break;
        }
        drawn = scene.idle();
    }
    let delay = scene
        .window
        .ctx
        .options(|options| options.input_options.max_double_click_delay);
    assert!(
        drawn.repaint_delay > Duration::ZERO
            && drawn.repaint_delay <= Duration::from_secs_f64(delay),
        "a repaint when the hold ends: {:?}",
        drawn.repaint_delay
    );
    // Once the hold has passed, nothing asks for a repaint: the hold was what asked.
    scene.wait(APART);
    assert_eq!(scene.idle().repaint_delay, Duration::MAX);
}

// TC-GUI-24
#[test]
fn a_cell_with_no_folder_opens_nothing_and_its_window_has_no_open_folder() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    assert_eq!(scene.double_click(at.portraits).open, None);
    let (_, drawn) = scene.click(at.portraits);
    assert!(shows(&drawn, "/co/ portraits"));
    assert!(drawn.all("Open folder").is_empty());
    scene.click(at.three);
    scene.wait(APART);
    let button = scene.idle().one("Open folder").center();
    scene.frame(press(button));
    let (response, _) = scene.frame(release(button));
    let folder = PathBuf::from("exports/co Midcup Map/Players/03 - B");
    assert_eq!(response.open, Some(Open::Folder(folder)));
}

/// `pos`'s cell pinned and the pointer rested on its window's Open folder past
/// the tooltip delay: the frame that follows.
fn rested_on_open_folder(scene: &mut Scene, pos: Pos2) -> Drawn {
    scene.click(pos);
    // egui hides the tooltip of a widget the pointer reached in the 0.1 s after a
    // click: the wait keeps the pinning click back before the pointer moves on.
    scene.wait(0.2);
    let delay = f64::from(scene.window.ctx.global_style().interaction.tooltip_delay);
    let button = scene.idle().one("Open folder").center();
    scene.hover(button);
    scene.wait(delay + 0.1);
    // A popup's first open frame only measures: the next one shows the tooltip.
    scene.idle();
    scene.idle()
}

/// Whether a text run of `text` was painted this frame.
fn paints(drawn: &Drawn, text: &str) -> bool {
    drawn
        .shapes
        .iter()
        .any(|shape| matches!(shape, Shape::Text(shape) if shape.galley.text() == text))
}

// The archive has no folder of its own: Open folder shows it in its folder, and
// the tooltip promises no selection since no Linux file manager makes one.
#[test]
fn an_archive_cell_s_open_folder_tooltip_names_only_the_folder() {
    let mut scene = Scene::new();
    scene.rows = vec![archive_row()];
    let cell = scene.idle().one("07").center();
    let drawn = rested_on_open_folder(&mut scene, cell);
    assert!(
        paints(&drawn, "Opens the folder holding this archive"),
        "the tooltip drawn"
    );
}

/// The Open folder button's node in `drawn`.
fn open_folder_node(drawn: &Drawn) -> &egui::accesskit::Node {
    drawn
        .nodes
        .iter()
        .find(|node| {
            node.role() == egui::accesskit::Role::Button && node.label() == Some("Open folder")
        })
        .expect("the Open folder button")
}

#[test]
fn a_folder_cell_s_open_folder_has_no_tooltip() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    let drawn = rested_on_open_folder(&mut scene, at.three);
    let open = open_folder_node(&drawn);
    assert_eq!(open.description(), None, "no hover text on it");
}

/// What `open_folder_button` opens for the cell at `place` of `row`.
fn open_at(row: Row, place: Place) -> Option<Open> {
    let key = CellKey {
        row: row.key.clone(),
        place,
    };
    open_of(&[row], &key)
}

/// The player cell `index` of a row's first line, counted from 0.
fn player_place(index: usize) -> Place {
    Place::Position {
        line: 0,
        group: 0,
        index,
    }
}

/// One frame of `open_folder_button` alone over `open`, with `events`: whether it was
/// clicked, and what the frame drew.
fn open_folder_alone(
    window: &mut Headless,
    open: Option<&Open>,
    events: Vec<egui::Event>,
) -> (bool, Drawn) {
    let (button, drawn) = window.frame_with(events, |ui| open_folder_button(ui, open));
    (button.clicked(), drawn)
}

/// A click on the button `open_folder_alone` draws: whether the release's frame reported it.
fn click_alone(window: &mut Headless, open: Option<&Open>) -> bool {
    let (_, drawn) = open_folder_alone(window, open, Vec::new());
    let at = drawn.one("Open folder").center();
    open_folder_alone(window, open, press(at));
    open_folder_alone(window, open, release(at)).0
}

/// The pointer rested on the button `open_folder_alone` draws past the tooltip delay: the
/// frame that follows.
fn rested_alone(window: &mut Headless, open: Option<&Open>) -> Drawn {
    let (_, drawn) = open_folder_alone(window, open, Vec::new());
    let at = drawn.one("Open folder").center();
    open_folder_alone(window, open, vec![egui::Event::PointerMoved(at)]);
    window.time += f64::from(window.ctx.global_style().interaction.tooltip_delay) + 0.1;
    // A popup's first open frame only measures: the next one shows the tooltip.
    open_folder_alone(window, open, Vec::new());
    open_folder_alone(window, open, Vec::new()).1
}

#[test]
fn the_open_folder_button_of_a_folder_is_enabled_clicks_and_has_no_tooltip() {
    let open = open_at(co_row(), player_place(2));
    assert!(matches!(open, Some(Open::Folder(_))), "premise: {open:?}");
    let drawn = rested_alone(&mut Headless::new(), open.as_ref());
    assert!(!open_folder_node(&drawn).is_disabled());
    assert_eq!(open_folder_node(&drawn).description(), None, "no tooltip");
    assert!(click_alone(&mut Headless::new(), open.as_ref()), "clicked");
}

#[test]
fn the_open_folder_button_of_an_archive_s_cell_says_it_opens_the_archive_s_folder() {
    let open = open_at(archive_row(), player_place(6));
    assert!(matches!(open, Some(Open::Select(_))), "premise: {open:?}");
    let drawn = rested_alone(&mut Headless::new(), open.as_ref());
    assert!(paints(&drawn, "Opens the folder holding this archive"));
}

#[test]
fn the_open_folder_button_of_a_cell_with_no_folder_is_greyed_out() {
    let portraits = Place::Position {
        line: 0,
        group: 1,
        index: 0,
    };
    let open = open_at(co_row(), portraits);
    assert_eq!(open, None, "premise: the portraits cell has no folder");
    let (_, drawn) = open_folder_alone(&mut Headless::new(), open.as_ref(), Vec::new());
    assert!(open_folder_node(&drawn).is_disabled(), "drawn disabled");
    assert!(
        !click_alone(&mut Headless::new(), open.as_ref()),
        "not clicked"
    );
}

#[test]
fn a_finding_s_code_clicked_asks_for_the_help_at_it() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    let (_, drawn) = scene.click(at.three);
    let link = drawn.one("fpc_conflict").center();
    let (response, _) = scene.click(link);
    let code = response.help.expect("the help asked for");
    assert_eq!(
        (code.tool_id, code.code.as_ref()),
        ("compiler", "fpc_conflict")
    );
}

// A window opened over the pinned window (the help, at a finding's code) takes the
// clicks it covers.
// TC-GUI-24
#[test]
fn a_window_over_the_pinned_window_takes_the_click() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    let (_, drawn) = scene.click(at.three);
    scene.help = Some(window_rect(&drawn));
    let drawn = scene.settled();
    let button = drawn.one("Its button").center();
    assert!(
        scene.help.unwrap().contains(button),
        "premise: the button stands over the pinned window"
    );
    let (response, _) = scene.click(button);
    assert!(scene.help_clicked, "the click reached the window over it");
    assert_eq!(response.open, None, "the pinned window took nothing");
    assert!(shows(&scene.idle(), "/co/ 03"), "still pinned under it");
}

// A pin names its row by key, so it survives the rows being made again, and goes with
// its cell.
#[test]
fn a_pin_survives_new_rows_and_goes_with_its_cell() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    scene.click(at.three);
    scene.rows = vec![a_row(), co_row()];
    scene.hover(at.empty);
    let drawn = scene.idle();
    assert!(shows(&drawn, "/co/ 03"), "the same cell, a row lower");
    scene.rows = vec![a_row()];
    assert!(!any_window(&scene.idle()));
    scene.rows = vec![co_row(), a_row()];
    assert!(!any_window(&scene.idle()), "the pin was dropped");
}

/// The window's top box: the one rectangle 180 high painted in the darkest fill.
fn top_box(drawn: &Drawn) -> Rect {
    let fill = dark().extreme_bg_color;
    let boxes: Vec<Rect> = drawn
        .shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Rect(rect) if rect.fill == fill && rect.rect.height() == 180.0 => {
                Some(rect.rect)
            }
            _ => None,
        })
        .collect();
    assert_eq!(boxes.len(), 1, "one top box: {boxes:?}");
    boxes[0]
}

impl Scene {
    /// Where the picture `path` was drawn this frame, each time it was.
    fn drawn_at(&self, drawn: &Drawn, path: &str) -> Vec<Rect> {
        let texture = self.textures[&picture(path)].id();
        drawn
            .shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Mesh(mesh) if mesh.texture_id == texture => Some(mesh.calc_bounds()),
                _ => None,
            })
            .collect()
    }
}

/// How many pictures the frame drew.
fn pictures_drawn(drawn: &Drawn) -> usize {
    drawn
        .shapes
        .iter()
        .filter(|shape| matches!(shape, Shape::Mesh(_)))
        .count()
}

/// Where "No logo" was painted, its font size and its colour, each time it was.
fn no_logos(drawn: &Drawn) -> Vec<(Rect, f32, Color32)> {
    drawn
        .shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Text(text) if text.galley.text() == "No logo" => {
                let format = &text.galley.job.sections[0].format;
                let rect = text.galley.rect.translate(text.pos.to_vec2());
                Some((rect, format.font_id.size, format.color))
            }
            _ => None,
        })
        .collect()
}

/// Whether `a` and `b` stand within a hundredth of a point of each other.
fn close(a: Rect, b: Rect) -> bool {
    (a.min - b.min).length() < 0.01 && (a.max - b.max).length() < 0.01
}

/// A picture `size` texels big fitted in `area`: as large as it fits, its shape kept, centred.
fn fitted(size: egui::Vec2, area: Rect) -> Rect {
    let scale = (area.width() / size.x).min(area.height() / size.y);
    Rect::from_center_size(area.center(), size * scale)
}

// TC-GUI-31
#[test]
fn a_kit_s_texture_is_fitted_and_centred_in_the_box() {
    let mut scene = Scene::new();
    let gk = scene.idle().one("GK").center();
    let (_, drawn) = scene.click(gk);
    let top = top_box(&drawn);
    // The 2:1 texture at the draft's largest, 180 wide and 160 high: 180 × 90.
    let expected = Rect::from_center_size(top.center(), vec2(180.0, 90.0));
    let at_kit = scene.drawn_at(&drawn, KIT);
    assert_eq!(at_kit.len(), 1, "{at_kit:?}");
    assert!(close(at_kit[0], expected), "{at_kit:?} {expected:?}");
}

// TC-GUI-31
#[test]
fn the_portraits_fill_a_6_by_4_grid_in_slot_order_the_logo_last() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    let (_, drawn) = scene.click(at.portraits);
    let top = top_box(&drawn);
    // The draft's 2-point padding and gaps: six tiles across the box, four down.
    let tile_size = vec2(
        (top.width() - 4.0 - 5.0 * 2.0) / 6.0,
        (top.height() - 4.0 - 3.0 * 2.0) / 4.0,
    );
    let tile = |index: usize| {
        let (column, row) = ((index % 6) as f32, (index / 6) as f32);
        let min = top.min + vec2(2.0, 2.0) + vec2(column, row) * (tile_size + vec2(2.0, 2.0));
        Rect::from_min_size(min, tile_size)
    };
    for slot in (1..=23).filter(|slot| *slot != 20) {
        let expected = fitted(vec2(2.0, 3.0), tile(usize::from(slot) - 1));
        let at_slot = scene.drawn_at(&drawn, &portraits_file(slot));
        assert_eq!(at_slot.len(), 1, "slot {slot}");
        assert!(close(at_slot[0], expected), "slot {slot}: {at_slot:?}");
    }
    assert_eq!(pictures_drawn(&drawn), 22, "nothing in slot 20's tile");
    let logos = no_logos(&drawn);
    assert_eq!(logos.len(), 1, "{logos:?}");
    assert!(
        (logos[0].0.center() - tile(23).center()).length() < 0.01,
        "No logo centred in the last tile: {logos:?}"
    );
}

// TC-GUI-31
#[test]
fn a_player_s_portrait_and_the_logo_stand_in_the_box_s_bottom_corners() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    let (_, drawn) = scene.click(at.one);
    let top = top_box(&drawn);
    // Each corner a portraits tile's size, 44 × 43, 2 points in from the edges.
    let left = Rect::from_min_size(
        pos2(top.left() + 2.0, top.bottom() - 45.0),
        vec2(44.0, 43.0),
    );
    let right = Rect::from_min_size(
        pos2(top.right() - 46.0, top.bottom() - 45.0),
        vec2(44.0, 43.0),
    );
    let portrait = scene.drawn_at(&drawn, PORTRAIT_01);
    let logo = scene.drawn_at(&drawn, LOGO);
    assert_eq!((portrait.len(), logo.len()), (1, 1));
    let expected = fitted(vec2(2.0, 3.0), left);
    assert!(close(portrait[0], expected), "{portrait:?} {expected:?}");
    let expected = fitted(vec2(40.0, 40.0), right);
    assert!(close(logo[0], expected), "{logo:?} {expected:?}");
    assert_eq!(pictures_drawn(&drawn), 2);
}

// TC-GUI-32
#[test]
fn a_box_with_no_logo_reads_no_logo_where_the_logo_would_be() {
    let mut scene = Scene::new();
    let a = scene.idle().one("/a/").center();
    let (_, drawn) = scene.click(a);
    let top = top_box(&drawn);
    let logos = no_logos(&drawn);
    assert_eq!(logos.len(), 1, "{logos:?}");
    let (rect, size, colour) = logos[0];
    assert!((rect.center() - top.center()).length() < 0.01, "{rect:?}");
    assert_eq!((size, colour), (9.0, dark().weak_text_color()));
    assert_eq!(pictures_drawn(&drawn), 0);
}

// TC-GUI-31
#[test]
fn a_logo_smaller_than_the_box_stands_at_its_own_size() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    let (_, drawn) = scene.click(at.label);
    let top = top_box(&drawn);
    let logo = scene.drawn_at(&drawn, LOGO);
    assert_eq!(logo.len(), 1, "{logo:?}");
    let expected = Rect::from_center_size(top.center(), vec2(40.0, 40.0));
    assert!(close(logo[0], expected), "{logo:?} {expected:?}");
}

// TC-GUI-31
#[test]
fn the_text_under_the_box_starts_at_one_height_whatever_the_box_holds() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    let gk = scene.idle().one("GK").center();
    let mut tops = Vec::new();
    for (spot, place) in [
        (at.label, "co Midcup Map"),
        (gk, "Kits/g1"),
        (at.portraits, "Portraits in the player folders"),
        (at.one, "Players/01 - A"),
    ] {
        let (_, drawn) = scene.click(spot);
        assert!(
            pictures_drawn(&drawn) > 0,
            "premise: {place}'s box holds pictures"
        );
        tops.push(drawn.one(place).top());
    }
    assert!(tops.iter().all(|top| *top == tops[0]), "{tops:?}");
}

#[test]
fn only_the_shown_cell_s_pictures_are_asked_for() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    scene.click(at.one);
    scene.asked.clear();
    scene.idle();
    let mut asked: Vec<&str> = scene.asked.iter().map(|file| file.path.as_str()).collect();
    asked.sort_unstable();
    assert_eq!(asked, [PORTRAIT_01, LOGO]);
}

/// /co/'s cell at `place`.
fn co(place: Place) -> CellKey {
    CellKey {
        row: "co Midcup Map".to_owned(),
        place,
    }
}

/// /co/'s player 03, its portraits and its kit K6.
const THREE: Place = Place::Position {
    line: 0,
    group: 0,
    index: 2,
};
const PORTRAITS: Place = Place::Position {
    line: 0,
    group: 1,
    index: 0,
};
const K6: Place = Place::Position {
    line: 0,
    group: 2,
    index: 6,
};

/// The rectangles the frame stroked in the selection colour, 2 points wide (the
/// draft's outline): each with its index in the frame's shapes for its clip.
fn outlines(drawn: &Drawn) -> Vec<(usize, Rect)> {
    let colour = dark().selection.stroke.color;
    drawn
        .shapes
        .iter()
        .enumerate()
        .filter_map(|(index, shape)| match shape {
            Shape::Rect(rect) if rect.stroke.color == colour && rect.stroke.width == 2.0 => {
                Some((index, rect.rect))
            }
            _ => None,
        })
        .collect()
}

/// The outline's rects alone (see `outlines` for their shape indices).
fn outline_rects(drawn: &Drawn) -> Vec<Rect> {
    outlines(drawn).into_iter().map(|(_, rect)| rect).collect()
}

#[test]
fn cell_places_walks_the_label_then_each_line_s_cells_in_order() {
    let places: Vec<Place> = cell_places(&co_row()).map(|(place, _)| place).collect();
    let player = |index| Place::Position {
        line: 0,
        group: 0,
        index,
    };
    assert_eq!(
        places,
        [
            Place::Label,
            player(0),
            player(2),
            PORTRAITS,
            Place::Position {
                line: 0,
                group: 2,
                index: 0
            },
            K6
        ]
    );
}

// The pointer touches no cell of the grid in these tests: the window opens from the log
// line alone.
#[test]
fn a_log_line_pointing_at_a_cell_opens_its_window_after_the_hover_delay() {
    let mut scene = Scene::new();
    scene.idle();
    scene.pointing = Some(co(THREE));
    scene.idle();
    scene.wait(0.05);
    assert!(!shows(&scene.settled(), "/co/ 03"), "not before the delay");
    scene.wait(HOVER_DELAY);
    assert!(shows(&scene.settled(), "/co/ 03"), "after the delay");
    scene.pointing = None;
    assert!(!any_window(&scene.idle()), "closed when the line is left");
}

#[test]
fn a_log_line_pointing_at_a_cell_opens_nothing_while_another_is_pinned() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    scene.click(at.one);
    // The pointer leaves the grid for the log.
    scene.frame(vec![egui::Event::PointerGone]);
    scene.pointing = Some(co(THREE));
    scene.wait(APART);
    let drawn = scene.settled();
    assert!(shows(&drawn, "/co/ 01") && !shows(&drawn, "/co/ 03"));
    // Unpinned, a line pointing at another cell opens it: the pin was what held 03 back.
    assert!(
        !any_window(&scene.key(Key::Escape)),
        "premise: Esc closed 01"
    );
    scene.pointing = Some(co(PORTRAITS));
    scene.idle();
    scene.wait(HOVER_DELAY);
    assert!(shows(&scene.settled(), "/co/ portraits"));
}

#[test]
fn go_to_pins_and_outlines_the_cell_and_a_second_unpins_it_keeping_the_outline() {
    let mut scene = Scene::new();
    let drawn = scene.idle();
    // The label is read before its window opens, whose title reads the same.
    let (at, label) = (spots(&drawn), drawn.one("/co/"));
    scene.detail.go_to(co(THREE));
    let drawn = scene.settled();
    assert!(shows(&drawn, "/co/ 03"), "pinned");
    assert!(badge(&drawn).is_some(), "its pin shows");
    assert_eq!(outline_rects(&drawn), [drawn.one("03")]);

    scene.detail.go_to(co(THREE));
    let drawn = scene.settled();
    assert!(!any_window(&drawn), "unpinned");
    assert_eq!(
        outline_rects(&drawn),
        [drawn.one("03")],
        "the outline stays"
    );

    // A click in the grid pins another cell and leaves the outline where it is.
    let (_, drawn) = scene.click(at.one);
    assert!(shows(&drawn, "/co/ 01"));
    assert_eq!(outline_rects(&drawn), [drawn.one("03")]);

    // Another line's click moves it, to the label too.
    scene.detail.go_to(co(Place::Label));
    let drawn = scene.settled();
    assert_eq!(outline_rects(&drawn), [label]);
}

#[test]
fn go_to_scrolls_a_cell_out_of_view_into_it_once() {
    let mut scene = Scene::new();
    scene.window.ctx.global_style_mut(|style| {
        style.scroll_animation = egui::style::ScrollAnimation::none();
    });
    scene.window.screen = vec2(1280.0, 300.0);
    let others = (1..40).map(|n| Row {
        key: format!("a Midcup {n}"),
        ..a_row()
    });
    scene.rows = others.chain([co_row()]).collect();
    let drawn = scene.settled();
    assert!(
        drawn.all("K6").is_empty(),
        "premise: the last row is not drawn"
    );
    let rows_top = drawn.all("/a/")[0].top();

    scene.detail.go_to(co(K6));
    scene.idle();
    let drawn = scene.settled();
    let k6 = drawn.one("K6");
    assert!(
        k6.top() >= rows_top && k6.bottom() <= 300.0,
        "K6 in view, under the title row: {k6:?}"
    );

    // Scrolled back up by the member, the grid stays there.
    scene.frame(wheel(pos2(600.0, 150.0), vec2(0.0, 2000.0)));
    scene.wait(1.0);
    scene.idle();
    assert!(scene.idle().all("K6").is_empty(), "not scrolled to again");
}

/// A row of `cells` in the players group under the label `/t/`, for the
/// window-look tests.
fn look_row(cells: Vec<Cell>) -> Row {
    let mut players = vec![Position::Empty; 23];
    for (index, cell) in cells.into_iter().enumerate() {
        players[index] = Position::Cell(Box::new(cell));
    }
    Row {
        key: "look".to_owned(),
        label: Cell::new("/t/", CellState::FullOk),
        id: None,
        body: RowBody::Lines(vec![Line {
            name: None,
            groups: vec![players, vec![Position::Empty], vec![Position::Empty; 10]],
        }]),
        actions: Vec::new(),
        choice: None,
        tick: None,
        off: false,
        log_lines: Vec::new(),
    }
}

/// The window's look of `words`, `top_box` and `open_button` on the scene's
/// columns.
fn with_look(scene: &mut Scene, words: StateWords, top_box: bool, open_button: OpenButton) {
    scene.columns = Columns {
        window: WindowLook {
            words,
            top_box,
            open_button,
        },
        ..COLUMNS
    };
}

#[test]
fn a_window_without_a_top_box_starts_its_body_at_the_state_line() {
    let mut scene = Scene::new();
    with_look(&mut scene, StateWords::CHECK, false, OpenButton::CellFolder);
    // A cell with no place: the state line is the body's first.
    scene.rows = vec![look_row(vec![Cell::new("01", CellState::FullOk)])];
    let drawn = scene.settled();
    let (_, drawn) = scene.click(drawn.one("01").center());
    let window = window_rect(&drawn);
    // The window's 1 stroke, its bar, the 3 between two items, then the body's margin.
    let body_top = window.top() + 1.0 + BAR_HEIGHT + 3.0 + f32::from(BODY_MARGIN);
    let state = drawn.one("Checked");
    assert!(
        (state.top() - body_top).abs() <= 0.5,
        "the state line is the body's first: {state:?} at {body_top}"
    );
    let boxed = drawn.shapes.iter().any(|shape| {
        matches!(
            shape,
            Shape::Rect(rect)
                if rect.fill == dark().extreme_bg_color && rect.rect.height() == BOX_HEIGHT
        )
    });
    assert!(!boxed, "no top box painted");
}

#[test]
fn a_looks_words_name_the_states_and_rings() {
    const WORDS: StateWords = StateWords {
        unchecked: "Unread",
        checking: "Reading it",
        partial_ok: "Half",
        full_ok: "Fine",
        warning: "Mind",
        error: "Broken",
        done: "Finished",
        done_with_warnings: "Finished, warnings",
        done_with_errors: "Failed",
        blocked: "Skipped",
        blocked_by: None,
        off: "Left out",
    };
    let mut scene = Scene::new();
    with_look(&mut scene, WORDS, true, OpenButton::CellFolder);
    let ring = |text: &str, outline| Cell {
        outline: Some(outline),
        ..Cell::new(text, CellState::FullOk)
    };
    scene.rows = vec![look_row(vec![
        Cell::new("p1", CellState::FullOk),
        ring("p2", Outline::Warning),
        ring("p3", Outline::Error),
        Cell::new("p4", CellState::Unchecked),
        Cell::new("p5", CellState::Checking),
        Cell::new("p6", CellState::PartialOk),
        Cell::new("p7", CellState::Done),
        Cell::new("p8", CellState::DoneWithWarnings),
        Cell::new("p9", CellState::DoneWithErrors),
        Cell::new("p0", CellState::Blocked),
    ])];
    for (text, word) in [
        ("p1", "Fine"),
        ("p2", "Mind"),
        ("p3", "Broken"),
        ("p4", "Unread"),
        ("p5", "Reading it"),
        ("p6", "Half"),
        ("p7", "Finished"),
        ("p8", "Finished, warnings"),
        ("p9", "Failed"),
        ("p0", "Skipped"),
    ] {
        let drawn = scene.settled();
        let (_, drawn) = scene.click(drawn.one(text).center());
        assert!(shows(&drawn, &format!("/t/ {text}")), "{text}'s window");
        drawn.one(word);
        assert!(
            drawn.all("Checked").is_empty(),
            "{text}: the CHECK words are not shown"
        );
    }
}

#[test]
fn a_cells_window_shows_from_to_and_notes_in_order() {
    let mut scene = Scene::new();
    let paths = |cell: Cell| Cell {
        from: vec!["Old/A".to_owned(), "Old/B".to_owned()],
        to: Some("New/C".to_owned()),
        notes: vec!["A note.".to_owned()],
        ..cell
    };
    let to_only = Cell {
        from: Vec::new(),
        notes: Vec::new(),
        to: Some("New/D".to_owned()),
        ..cell("p2", "Players/02 - B", Vec::new())
    };
    scene.rows = vec![look_row(vec![
        paths(cell("p1", "Players/01 - A", Vec::new())),
        to_only,
        cell("p3", "Players/03 - C", Vec::new()),
    ])];
    let drawn = scene.settled();
    let (_, drawn) = scene.click(drawn.one("p1").center());
    let tops = [
        ("the state", drawn.one("Checked").top()),
        ("From", drawn.one("From").top()),
        ("Old/A", drawn.one("Old/A").top()),
        ("Old/B", drawn.one("Old/B").top()),
        ("To", drawn.one("To").top()),
        ("New/C", drawn.one("New/C").top()),
        ("the note", drawn.one("A note.").top()),
        ("the findings", drawn.one("No findings.").top()),
    ];
    for pair in tops.windows(2) {
        assert!(
            pair[0].1 < pair[1].1,
            "{} over {}: {:?}",
            pair[0].0,
            pair[1].0,
            tops
        );
    }

    let drawn = scene.settled();
    let (_, drawn) = scene.click(drawn.one("p2").center());
    assert!(drawn.all("From").is_empty(), "a To alone draws no From");
    drawn.one("To");
    drawn.one("New/D");

    let drawn = scene.settled();
    let (_, drawn) = scene.click(drawn.one("p3").center());
    assert!(drawn.all("From").is_empty(), "no paths, no From");
    assert!(drawn.all("To").is_empty(), "no path, no To");
}

/// Asserts the room between each two texts of `gaps`, the first over the second, within half a
/// point of its number.
fn assert_gaps(drawn: &Drawn, gaps: &[(&str, &str, f32)]) {
    for (over, under, expected) in gaps {
        let room = drawn.one(under).top() - drawn.one(over).bottom();
        assert!(
            (room - expected).abs() <= 0.5,
            "{room} between {over:?} and {under:?}, not {expected}"
        );
    }
}

#[test]
fn the_lines_stand_right_under_each_other_but_for_their_own_gaps() {
    let mut scene = Scene::new();
    let code = "fmdl_weights_not_normalized";
    let context = [("count", "16")];
    let message = finding(code, Severity::Info, folder("Old/Z"), &context);
    scene.rows = vec![look_row(vec![Cell {
        from: vec!["Old/A".to_owned(), "Old/B".to_owned()],
        to: Some("New/C".to_owned()),
        notes: vec!["A note.".to_owned(), "Another.".to_owned()],
        ..cell("p1", "Players/01 - A", vec![message])
    }])];
    let drawn = scene.settled();
    let (_, drawn) = scene.click(drawn.one("p1").center());
    let under_box = drawn.one("Players/01 - A").top() - top_box(&drawn).bottom();
    assert!((under_box - 8.0).abs() <= 0.5, "{under_box} under the box");
    let when = "In PES 2018 to 2021, a vertex's weights sum to neither 255 nor 0.";
    assert_gaps(
        &drawn,
        &[
            ("Players/01 - A", "Checked", 0.0),
            ("Checked", "From", 0.0),
            ("From", "Old/A", 2.0),
            ("Old/A", "Old/B", 2.0),
            ("Old/B", "To", 2.0),
            ("To", "New/C", 2.0),
            ("New/C", "A note.", 12.5),
            ("A note.", "Another.", 12.5),
            ("Another.", code, 12.5),
            (code, "Old/Z", 0.0),
            ("Old/Z", "count=16", 0.0),
            ("count=16", when, 2.0),
            (when, "Nothing to do.", 2.0),
            ("Nothing to do.", "Open folder", 6.0),
        ],
    );
}

#[test]
fn a_path_adds_no_room_to_the_gap_above_the_findings() {
    let mut scene = Scene::new();
    let from = vec!["Old/A".to_owned()];
    scene.rows = vec![look_row(vec![
        Cell {
            from: from.clone(),
            to: Some("New/C".to_owned()),
            ..cell("p1", "", Vec::new())
        },
        Cell {
            from,
            ..cell("p2", "", Vec::new())
        },
    ])];
    for (text, path) in [("p1", "New/C"), ("p2", "Old/A")] {
        let at = scene.settled().one(text).center();
        let (_, drawn) = scene.click(at);
        assert_gaps(&drawn, &[(path, "No findings.", 6.0)]);
    }
}

#[test]
fn a_cells_own_title_names_its_window() {
    let mut scene = Scene::new();
    scene.rows = vec![look_row(vec![Cell {
        title: Some("/t/ face 05".to_owned()),
        ..cell("p1", "Faces/XXX05 - A", Vec::new())
    }])];
    let drawn = scene.settled();
    let (_, drawn) = scene.click(drawn.one("p1").center());
    drawn.one("/t/ face 05");
    assert!(
        drawn.all("/t/ p1").is_empty(),
        "the cell's own rule's title is not shown"
    );
}

#[test]
fn the_export_folder_button_lands_the_labels_open() {
    let mut scene = Scene::new();
    with_look(
        &mut scene,
        StateWords::CHECK,
        false,
        OpenButton::ExportFolder,
    );
    let label_open = Open::Folder(PathBuf::from("exports/the old export"));
    let cell_open = Open::Folder(PathBuf::from("exports/the cell's folder"));
    let mut row = look_row(vec![Cell {
        open: Some(cell_open),
        ..cell("p1", "Players/01 - A", Vec::new())
    }]);
    row.label.open = Some(label_open.clone());
    scene.rows = vec![row];
    let drawn = scene.settled();
    let (_, drawn) = scene.click(drawn.one("p1").center());
    drawn.one("Open the old folder");
    assert!(
        drawn.all("Open folder").is_empty(),
        "the cell's own button is not shown"
    );
    let button = scene.settled().one("Open the old folder").center();
    let (response, _) = scene.click(button);
    assert_eq!(
        response.open,
        Some(label_open),
        "the label's open, not the cell's"
    );

    // A label with no open greys the button out; the pin on p1 survives the
    // rows' label losing its open, the row's key and the cell's place unchanged.
    scene.rows[0].label.open = None;
    let drawn = scene.settled();
    let node = drawn
        .nodes
        .iter()
        .find(|node| node.label() == Some("Open the old folder"))
        .expect("the button's node");
    assert!(node.is_disabled(), "greyed out with no label open");
}
