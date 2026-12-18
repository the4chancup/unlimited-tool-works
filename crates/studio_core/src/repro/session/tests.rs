use std::fs;

use super::*;
use crate::repro::{Bundle, read_bundle, tests::zip_text};
use crate::shell::test_harness::TestDir;

/// A fixed header: `started` at 2026-11-21 09:30:15 UTC, so the
/// session's folder is `2026-11-21-093015-<pid>`.
fn header(pid: u32) -> SessionHeader {
    SessionHeader {
        version: "v-test".to_owned(),
        os: "test-os".to_owned(),
        started: jiff::civil::date(2026, 11, 21)
            .at(9, 30, 15, 0)
            .to_zoned(jiff::tz::TimeZone::UTC)
            .unwrap(),
        pid,
    }
}

/// The step's op table, as recorded and as the bundle hands it back.
fn op() -> toml::Table {
    toml::from_str("kind = \"player\"\nid = 70101\n").unwrap()
}

/// A stub tool's messages in order: a step with its op, a kept
/// input, and a kept output written twice to one path.
fn messages() -> Vec<SessionMessage> {
    vec![
        SessionMessage::Step {
            seconds: 0.5,
            tool: "stub".to_owned(),
            what: "opened C:/Data/in/EDIT00000000 (10 bytes)".to_owned(),
            op: Some(op()),
        },
        SessionMessage::Input {
            tool: "stub".to_owned(),
            path: Path::new("C:/Data/in/EDIT00000000").to_path_buf(),
            file: SessionFile::Raw(Arc::from(&b"INPUT_BYTES"[..])),
        },
        SessionMessage::Output {
            tool: "stub".to_owned(),
            path: Path::new("C:/Data/out/EDIT00000000").to_path_buf(),
            file: SessionFile::Raw(Arc::from(&b"WRITE_A"[..])),
        },
        SessionMessage::Output {
            tool: "stub".to_owned(),
            path: Path::new("C:/Data/out/EDIT00000000").to_path_buf(),
            file: SessionFile::Raw(Arc::from(&b"WRITE_B_BYTES"[..])),
        },
    ]
}

/// `folder`'s `journal.toml` as written text and as a parsed table.
fn journal(folder: &Path) -> (String, toml::Table) {
    let text = fs::read_to_string(folder.join("journal.toml")).unwrap();
    let doc = toml::from_str(&text).unwrap();
    (text, doc)
}

/// `folder` read as a bundle: `session_bundle`'s bytes written to a
/// zip `read_bundle` then reads. These folders hold no packed rows.
fn folder_bundle(dir: &Path, folder: &Path, home: Option<&str>) -> Bundle {
    let out = dir.join("session.zip");
    fs::write(&out, session_bundle(folder, home).unwrap()).unwrap();
    read_bundle(&out, |_| panic!("the folder holds no packed rows")).unwrap()
}

/// A session's frames in order: the header, a step with its op and
/// one without, a 300 KB kept input, a kept output and both closing
/// frames (a codec round trip, not a real sequence).
fn frames() -> Vec<SessionFrame> {
    vec![
        SessionFrame::Header(header(4242)),
        SessionFrame::Message(SessionMessage::Step {
            seconds: 0.5,
            tool: "stub".to_owned(),
            what: "opened C:/Data/in/EDIT00000000 (10 bytes)".to_owned(),
            op: Some(op()),
        }),
        SessionFrame::Message(SessionMessage::Step {
            seconds: 1.25,
            tool: "stub".to_owned(),
            what: "picked the next row".to_owned(),
            op: None,
        }),
        SessionFrame::Message(SessionMessage::Input {
            tool: "stub".to_owned(),
            path: Path::new("C:/Data/in/EDIT00000000").to_path_buf(),
            file: SessionFile::Raw(Arc::from(vec![7_u8; 300 * 1024].as_slice())),
        }),
        SessionFrame::Message(SessionMessage::Output {
            tool: "stub".to_owned(),
            path: Path::new("C:/Data/out/EDIT00000000").to_path_buf(),
            file: SessionFile::Raw(Arc::from(&b"WRITE_A"[..])),
        }),
        SessionFrame::Closed,
        SessionFrame::Crashed,
    ]
}

/// `read` is `written`, field by field; a header's `started`
/// compares as text so a dropped time zone fails too.
fn assert_frame_eq(read: &SessionFrame, written: &SessionFrame) {
    match (read, written) {
        (SessionFrame::Header(read), SessionFrame::Header(written)) => {
            assert_eq!(read.version, written.version);
            assert_eq!(read.os, written.os);
            assert_eq!(read.started.to_string(), written.started.to_string());
            assert_eq!(read.pid, written.pid);
        }
        (SessionFrame::Message(read), SessionFrame::Message(written)) => {
            assert_message_eq(read, written)
        }
        (SessionFrame::Closed, SessionFrame::Closed) => {}
        (SessionFrame::Crashed, SessionFrame::Crashed) => {}
        _ => panic!("the frames' kinds differ"),
    }
}

/// `read` is `written`, field by field.
fn assert_message_eq(read: &SessionMessage, written: &SessionMessage) {
    match (read, written) {
        (
            SessionMessage::Step {
                seconds: r_seconds,
                tool: r_tool,
                what: r_what,
                op: r_op,
            },
            SessionMessage::Step {
                seconds: w_seconds,
                tool: w_tool,
                what: w_what,
                op: w_op,
            },
        ) => {
            assert_eq!(
                (r_seconds, r_tool, r_what, r_op),
                (w_seconds, w_tool, w_what, w_op)
            );
        }
        (
            SessionMessage::Input {
                tool: r_tool,
                path: r_path,
                file: r_file,
            },
            SessionMessage::Input {
                tool: w_tool,
                path: w_path,
                file: w_file,
            },
        )
        | (
            SessionMessage::Output {
                tool: r_tool,
                path: r_path,
                file: r_file,
            },
            SessionMessage::Output {
                tool: w_tool,
                path: w_path,
                file: w_file,
            },
        ) => {
            assert_eq!((r_tool, r_path, r_file), (w_tool, w_path, w_file));
        }
        _ => panic!("the messages' kinds differ"),
    }
}

// A session folder holds the header, the step and its op, the input
// row, one row per write to the output path and the closing `[end]`;
// `outputs/` holds the second write only. Read back as a bundle it
// gives the step, the input and the one output.
// ST-REP-06
#[test]
fn a_session_folder_holds_the_record_and_bundles_it() {
    let dir = TestDir::new("session");
    let root = dir.path().join("sessions");
    let mut writer = SessionWriter::new(&root, header(4242));
    for message in messages() {
        writer.write(&message).unwrap();
    }
    writer.end(SessionEnd::Closed).unwrap();

    let folder = root.join("2026-11-21-093015-4242");
    let (text, doc) = journal(&folder);
    assert_eq!(doc["version"].as_str(), Some("v-test"));
    assert_eq!(doc["os"].as_str(), Some("test-os"));
    assert_eq!(
        doc["started"].as_datetime().unwrap().to_string(),
        "2026-11-21T09:30:15+00:00",
        "{text}"
    );
    assert_eq!(doc["pid"].as_integer(), Some(4242));
    let steps = doc["step"].as_array().unwrap();
    assert_eq!(steps.len(), 1, "{text}");
    assert_eq!(steps[0]["seconds"].as_float(), Some(0.5));
    assert_eq!(steps[0]["tool"].as_str(), Some("stub"));
    assert_eq!(
        steps[0]["what"].as_str(),
        Some("opened C:/Data/in/EDIT00000000 (10 bytes)")
    );
    assert_eq!(steps[0]["op"]["kind"].as_str(), Some("player"));
    assert_eq!(steps[0]["op"]["id"].as_integer(), Some(70101));
    let inputs = doc["input"].as_array().unwrap();
    assert_eq!(inputs.len(), 1, "{text}");
    assert_eq!(inputs[0]["tool"].as_str(), Some("stub"));
    assert_eq!(inputs[0]["path"].as_str(), Some("C:/Data/in/EDIT00000000"));
    assert_eq!(inputs[0]["size"].as_integer(), Some(11));
    assert_eq!(inputs[0]["entry"].as_str(), Some("inputs/0-EDIT00000000"));
    let outputs = doc["output"].as_array().unwrap();
    assert_eq!(outputs.len(), 2, "one row per write to the path: {text}");
    assert_eq!(outputs[0]["size"].as_integer(), Some(7));
    assert_eq!(outputs[0]["entry"].as_str(), Some("outputs/0-EDIT00000000"));
    assert_eq!(outputs[1]["size"].as_integer(), Some(13));
    assert_eq!(outputs[1]["entry"].as_str(), Some("outputs/0-EDIT00000000"));
    assert_eq!(doc["end"]["how"].as_str(), Some("closed"), "{text}");
    assert!(
        !text.contains("\n\n# ok"),
        "no blank line before a block's marker: {text}"
    );

    assert_eq!(
        fs::read(folder.join("inputs/0-EDIT00000000")).unwrap(),
        b"INPUT_BYTES"
    );
    let names: Vec<String> = fs::read_dir(folder.join("outputs"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(
        names,
        ["0-EDIT00000000"],
        "the path's one file, replaced at each write"
    );
    assert_eq!(
        fs::read(folder.join("outputs/0-EDIT00000000")).unwrap(),
        b"WRITE_B_BYTES"
    );

    let bundle = folder_bundle(dir.path(), &folder, None);
    assert_eq!(bundle.steps.len(), 1);
    assert_eq!(bundle.steps[0].op, Some(op()));
    assert_eq!(bundle.inputs.len(), 1);
    assert_eq!(bundle.inputs[0].bytes, b"INPUT_BYTES");
    assert_eq!(
        bundle.outputs.len(),
        1,
        "of the path's rows the last counts"
    );
    assert_eq!(bundle.outputs[0].bytes, b"WRITE_B_BYTES");
}

// `[end]` says how the session ended — `ended` when the link
// dropped, `crashed` on a handled crash — and only the first `end`
// counts: a second writes nothing.
// ST-REP-07
#[test]
fn the_first_end_block_says_how_the_session_ended() {
    let dir = TestDir::new("session_end");
    let root = dir.path().join("sessions");
    let mut writer = SessionWriter::new(&root, header(4242));
    for message in messages() {
        writer.write(&message).unwrap();
    }
    writer.end(SessionEnd::Ended).unwrap();
    writer.end(SessionEnd::Crashed).unwrap();

    let (text, doc) = journal(&root.join("2026-11-21-093015-4242"));
    assert_eq!(
        doc["end"]["how"].as_str(),
        Some("ended"),
        "the first end counts: {text}"
    );
    assert_eq!(
        text.matches("\n[end]\n").count(),
        1,
        "the second end wrote nothing: {text}"
    );

    let mut writer = SessionWriter::new(&root, header(4243));
    for message in messages() {
        writer.write(&message).unwrap();
    }
    writer.end(SessionEnd::Crashed).unwrap();
    let (text, doc) = journal(&root.join("2026-11-21-093015-4243"));
    assert_eq!(doc["end"]["how"].as_str(), Some("crashed"), "{text}");
}

// A `journal.toml` whose last `[[step]]` block is cut anywhere — inside a
// string, on a line boundary or inside an op's number — still gives the
// earlier steps: the bundle reads up to the last `# ok` marker and the
// cut block is dropped whole. (The file is written as the writer leaves
// it: every block ends with its marker line.)
// ST-REP-07
#[test]
fn a_journal_block_cut_mid_write_is_dropped() {
    let dir = TestDir::new("session_cut");
    let folder = dir.path().join("2026-11-21-093015-4242");
    fs::create_dir(&folder).unwrap();
    let head = "version = \"v-test\"\nos = \"test-os\"\n\
            started = 2026-11-21T09:30:15+00:00\npid = 4242\n# ok\n\
            [[step]]\nseconds = 0.5\ntool = \"stub\"\nwhat = \"opened x\"\n# ok\n";
    let last_block = "[[step]]\nseconds = 1.0\ntool = \"stub\"\n\
            what = \"edited x\"\n[step.op]\nkind = \"player\"\nid = 70101\n# ok\n";
    for cut in [
        // On the line boundary after `what`, before `[step.op]`.
        last_block.find("[step.op]").unwrap(),
        // Inside the op's number (`id = 7010` parses as a different op).
        last_block.find("70101").unwrap() + 4,
        // Inside the `what` string.
        last_block.find("edited").unwrap() + 4,
    ] {
        fs::write(
            folder.join("journal.toml"),
            format!("{head}{}", &last_block[..cut]),
        )
        .unwrap();
        let bundle = folder_bundle(dir.path(), &folder, None);
        assert_eq!(
            bundle.steps.len(),
            1,
            "the cut at {cut} leaves only the first step"
        );
        assert_eq!(bundle.steps[0].what, "opened x");
    }
    // Cut inside "→", two of its three bytes written: still the cut
    // block alone is dropped.
    let arrow_block = last_block.replace("edited x", "Height 183 →");
    let mut cut = head.as_bytes().to_vec();
    let arrow = arrow_block.find('→').unwrap();
    cut.extend_from_slice(&arrow_block.as_bytes()[..arrow + 2]);
    fs::write(folder.join("journal.toml"), cut).unwrap();
    let bundle = folder_bundle(dir.path(), &folder, None);
    assert_eq!(
        bundle.steps.len(),
        1,
        "the block cut mid-character is dropped"
    );
}

// Two tools writing one path keep two outputs, as `keep_output` does:
// the session keys an output by its tool and path.
// ST-REP-06
#[test]
fn two_tools_writing_one_path_keep_two_outputs() {
    let dir = TestDir::new("session_two_tools");
    let root = dir.path().join("sessions");
    let mut writer = SessionWriter::new(&root, header(4242));
    for tool in ["stub", "other"] {
        writer
            .write(&SessionMessage::Output {
                tool: tool.to_owned(),
                path: Path::new("C:/Data/out/EDIT00000000").to_path_buf(),
                file: SessionFile::Raw(Arc::from(tool.as_bytes())),
            })
            .unwrap();
    }
    let folder = root.join("2026-11-21-093015-4242");
    let bundle = folder_bundle(dir.path(), &folder, None);
    let bytes: Vec<&[u8]> = bundle.outputs.iter().map(|out| &out.bytes[..]).collect();
    assert_eq!(bytes, [&b"stub"[..], &b"other"[..]]);
}

// One session's files in order: two inputs (one file name), two
// output paths of one tool, then the first path written again. The
// bundle's outputs keep first-write order, the first holding its
// second write.
// ST-REP-06
#[test]
fn the_session_keeps_every_input_and_the_outputs_in_write_order() {
    let dir = TestDir::new("session_files");
    let root = dir.path().join("sessions");
    let mut writer = SessionWriter::new(&root, header(4242));
    for (path, bytes) in [
        ("C:/Data/a/EDIT00000000", &b"INPUT_A"[..]),
        ("D:/Data/b/EDIT00000000", &b"INPUT_B"[..]),
    ] {
        writer
            .write(&SessionMessage::Input {
                tool: "stub".to_owned(),
                path: Path::new(path).to_path_buf(),
                file: SessionFile::Raw(Arc::from(bytes)),
            })
            .unwrap();
    }
    for (path, bytes) in [
        ("C:/Data/out/one.bin", &b"OUT1_A"[..]),
        ("C:/Data/out/two.bin", &b"OUT2"[..]),
        ("C:/Data/out/one.bin", &b"OUT1_B"[..]),
    ] {
        writer
            .write(&SessionMessage::Output {
                tool: "stub".to_owned(),
                path: Path::new(path).to_path_buf(),
                file: SessionFile::Raw(Arc::from(bytes)),
            })
            .unwrap();
    }

    let folder = root.join("2026-11-21-093015-4242");
    assert_eq!(
        fs::read(folder.join("inputs/0-EDIT00000000")).unwrap(),
        b"INPUT_A"
    );
    assert_eq!(
        fs::read(folder.join("inputs/1-EDIT00000000")).unwrap(),
        b"INPUT_B"
    );

    let bundle = folder_bundle(dir.path(), &folder, None);
    assert_eq!(bundle.inputs.len(), 2);
    let paths: Vec<&str> = bundle.outputs.iter().map(|out| out.path.as_str()).collect();
    assert_eq!(paths, ["C:/Data/out/one.bin", "C:/Data/out/two.bin"]);
    assert_eq!(
        bundle.outputs[0].bytes, b"OUT1_B",
        "the path's second write counts"
    );
    assert_eq!(bundle.outputs[1].bytes, b"OUT2");
}

// A new session's first write makes its folder and leaves the five
// newest of the seven already there; a folder not named like a
// session and a plain file are left alone.
// ST-REP-08
#[test]
fn a_new_session_keeps_only_the_five_newest_session_folders() {
    let dir = TestDir::new("session_prune");
    let root = dir.path().join("sessions");
    for day in 10..=16 {
        fs::create_dir_all(root.join(format!("2026-11-{day}-120000-1"))).unwrap();
    }
    fs::create_dir_all(root.join("notes")).unwrap();
    fs::write(root.join("stray.txt"), "not a session").unwrap();
    // Session-shaped but not session names: a letter inside an
    // otherwise well-shaped name, and a three-digit year. Both sort
    // before the dated folders, so a lax name check would prune them.
    for name in ["0000-0a-00-000000-0", "202-11-10-120000-1"] {
        fs::create_dir_all(root.join(name)).unwrap();
    }

    let mut writer = SessionWriter::new(&root, header(4242));
    writer
        .write(&SessionMessage::Step {
            seconds: 0.0,
            tool: "stub".to_owned(),
            what: "a step".to_owned(),
            op: None,
        })
        .unwrap();

    let mut names: Vec<String> = fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "0000-0a-00-000000-0",
            "202-11-10-120000-1",
            "2026-11-12-120000-1",
            "2026-11-13-120000-1",
            "2026-11-14-120000-1",
            "2026-11-15-120000-1",
            "2026-11-16-120000-1",
            "2026-11-21-093015-4242",
            "notes",
            "stray.txt",
        ]
    );
}

// However the disk lists the session folders — NTFS hands them over in
// name order, but nothing promises it — the folders a new session
// deletes are the oldest by name, oldest first, never the first ones
// the listing happened to meet.
#[test]
fn the_folders_beyond_the_newest_five_are_the_oldest_whatever_order_they_come_in() {
    let folders: Vec<PathBuf> = (10..=16)
        .rev()
        .map(|day| PathBuf::from(format!("2026-11-{day}-120000-1")))
        .collect();
    let folders = beyond_kept(folders);
    assert_eq!(
        folders,
        [
            PathBuf::from("2026-11-10-120000-1"),
            PathBuf::from("2026-11-11-120000-1"),
        ],
        "the two oldest, oldest first"
    );
}

// A window that records nothing makes no folder: `end` alone
// writes nothing.
// ST-REP-08
#[test]
fn a_session_that_records_nothing_leaves_no_folder() {
    let dir = TestDir::new("session_empty");
    let root = dir.path().join("sessions");
    let mut writer = SessionWriter::new(&root, header(4242));
    writer.end(SessionEnd::Closed).unwrap();
    assert!(!root.exists(), "no folder was ever made");
}

// The folder's journal keeps paths whole — it stays on the member's
// own disk — while the bundle it becomes writes the home folder as
// `~` in step lines and file paths, as `write_bundle` does.
#[test]
fn the_bundle_redacts_the_home_folder_the_journal_keeps_it_whole() {
    let dir = TestDir::new("session_redact");
    let root = dir.path().join("sessions");
    let mut writer = SessionWriter::new(&root, header(4242));
    writer
        .write(&SessionMessage::Step {
            seconds: 0.5,
            tool: "stub".to_owned(),
            what: "opened C:/Users/Alice/EDIT00000000".to_owned(),
            op: None,
        })
        .unwrap();
    writer
        .write(&SessionMessage::Input {
            tool: "stub".to_owned(),
            path: Path::new("C:/Users/Alice/in/EDIT00000000").to_path_buf(),
            file: SessionFile::Raw(Arc::from(&b"SAVE"[..])),
        })
        .unwrap();

    let folder = root.join("2026-11-21-093015-4242");
    let (text, _) = journal(&folder);
    assert!(
        text.contains("C:/Users/Alice/EDIT00000000"),
        "the folder's journal keeps the path whole: {text}"
    );
    assert!(text.contains("C:/Users/Alice/in/EDIT00000000"), "{text}");

    let out = dir.path().join("session.zip");
    fs::write(
        &out,
        session_bundle(&folder, Some("C:/Users/Alice")).unwrap(),
    )
    .unwrap();
    let journal = zip_text(&out, "journal.toml");
    assert!(
        journal.contains("what = \"opened ~/EDIT00000000\""),
        "the step line is redacted: {journal}"
    );
    assert!(
        journal.contains("path = \"~/in/EDIT00000000\""),
        "the input's path is redacted: {journal}"
    );
}

// Every frame kind written to the pipe's bytes reads back equal —
// a kept file's bytes included — and the input's end reads `None`.
#[test]
fn frames_written_to_the_pipe_read_back() {
    let mut bytes = Vec::new();
    for frame in frames() {
        write_frame(&mut bytes, &frame).unwrap();
    }

    let mut input = &bytes[..];
    for written in frames() {
        let read = read_frame(&mut input)
            .unwrap()
            .expect("a frame was written");
        assert_frame_eq(&read, &written);
    }
    assert!(
        read_frame(&mut input).unwrap().is_none(),
        "the frames' end is `None`"
    );
}

// The pipe cut inside the input's 300 KB body reads the frames
// before it, then `None`: the window died mid-send and the partial
// frame is dropped.
#[test]
fn a_frame_cut_mid_send_is_dropped() {
    let frames = frames();
    let mut bytes = Vec::new();
    for frame in &frames {
        write_frame(&mut bytes, frame).unwrap();
    }
    // The input is the fourth frame; cut it inside its body.
    let mut head = Vec::new();
    for frame in &frames[..4] {
        write_frame(&mut head, frame).unwrap();
    }
    let cut = head.len() - 150 * 1024;

    let mut input = &bytes[..cut];
    for written in &frames[..3] {
        let read = read_frame(&mut input)
            .unwrap()
            .expect("a frame was written");
        assert_frame_eq(&read, written);
    }
    assert!(
        read_frame(&mut input).unwrap().is_none(),
        "the cut frame is dropped, `None` like the pipe's end"
    );
}

/// A `Read` whose every `read` fails with `kind`.
struct FailingRead(io::ErrorKind);

impl Read for FailingRead {
    fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::from(self.0))
    }
}

// An error of another kind surfaces: only `UnexpectedEof` — a window
// dying mid-send — reads as the pipe's end.
#[test]
fn a_read_error_that_is_not_eof_is_an_error() {
    let mut input = FailingRead(io::ErrorKind::BrokenPipe);
    let error = match read_frame(&mut input) {
        Ok(_) => panic!("the read did not fail"),
        Err(error) => error,
    };
    assert_eq!(error.kind(), io::ErrorKind::BrokenPipe);
}

// A second writer with the same header adopts the folder the first
// made: the journal's bytes up to the first writer's end stand, the
// next input lands at the row count's index, and a write to the
// output's tool and path replaces `outputs/0-…`.
// ST-REP-10
#[test]
fn a_second_writer_adopts_the_folder_and_writes_on() {
    let dir = TestDir::new("session_adopt");
    let root = dir.path().join("sessions");
    let mut first = SessionWriter::new(&root, header(4242));
    for (path, bytes) in [
        ("C:/Data/a/EDIT00000000", &b"INPUT_A"[..]),
        ("D:/Data/b/EDIT00000000", &b"INPUT_B"[..]),
    ] {
        first
            .write(&SessionMessage::Input {
                tool: "stub".to_owned(),
                path: Path::new(path).to_path_buf(),
                file: SessionFile::Raw(Arc::from(bytes)),
            })
            .unwrap();
    }
    for (path, bytes) in [
        ("C:/Data/out/EDIT00000000", &b"WRITE_A"[..]),
        ("C:/Data/out/other.bin", &b"WRITE_OTHER"[..]),
    ] {
        first
            .write(&SessionMessage::Output {
                tool: "stub".to_owned(),
                path: Path::new(path).to_path_buf(),
                file: SessionFile::Raw(Arc::from(bytes)),
            })
            .unwrap();
    }
    let folder = root.join("2026-11-21-093015-4242");
    let written = fs::read(folder.join("journal.toml")).unwrap();

    let mut second = SessionWriter::new(&root, header(4242));
    second
        .write(&SessionMessage::Input {
            tool: "stub".to_owned(),
            path: Path::new("E:/Data/c/EDIT00000000").to_path_buf(),
            file: SessionFile::Raw(Arc::from(&b"INPUT_C"[..])),
        })
        .unwrap();
    second
        .write(&SessionMessage::Output {
            tool: "stub".to_owned(),
            path: Path::new("C:/Data/out/other.bin").to_path_buf(),
            file: SessionFile::Raw(Arc::from(&b"WRITE_B"[..])),
        })
        .unwrap();

    assert_eq!(
        fs::read(folder.join("inputs/2-EDIT00000000")).unwrap(),
        b"INPUT_C",
        "the third input, not a second inputs/0"
    );
    assert_eq!(
        fs::read(folder.join("outputs/1-other.bin")).unwrap(),
        b"WRITE_B",
        "the adopted output path keeps its first index"
    );
    let journal = fs::read(folder.join("journal.toml")).unwrap();
    assert_eq!(
        &journal[..written.len()],
        &written[..],
        "the first writer's bytes are unchanged"
    );
}

// A `journal.toml` that cannot be read — a directory here, not a
// missing file — is the first write's error naming it, never a fresh
// folder made over it.
// ST-REP-10
#[test]
fn an_unreadable_journal_is_an_error_not_a_fresh_folder() {
    let dir = TestDir::new("session_journal_dir");
    let root = dir.path().join("sessions");
    let folder = root.join("2026-11-21-093015-4242");
    fs::create_dir_all(folder.join("journal.toml")).unwrap();

    let mut writer = SessionWriter::new(&root, header(4242));
    let error = writer
        .write(&SessionMessage::Step {
            seconds: 0.5,
            tool: "stub".to_owned(),
            what: "a step".to_owned(),
            op: None,
        })
        .expect_err("the unreadable journal is the write's error");
    assert!(
        format!("{error:#}").contains("journal.toml"),
        "the error names the journal: {error:#}"
    );
    assert!(
        !folder.join("inputs").exists() && !folder.join("outputs").exists(),
        "no fresh folder was made"
    );
}

// A `journal.toml` with no `# ok` marker, whatever left it, is not
// adopted: the next writer of that session's folder starts the journal
// afresh, from the header through its own step.
#[test]
fn a_journal_with_no_marker_gives_way_to_a_fresh_folder() {
    let dir = TestDir::new("session_no_marker");
    let root = dir.path().join("sessions");
    let folder = root.join("2026-11-21-093015-4242");
    fs::create_dir_all(&folder).unwrap();
    // Another session's header — pid 4243 where the writer's is 4242 —
    // cut before its `# ok` marker: a writer that adopted the file and
    // appended its step would leave a pid and a missing marker a fresh
    // journal never holds.
    let head = toml_block(&SessionDoc::header(&header(4242)).unwrap()).unwrap();
    let other = toml_block(&SessionDoc::header(&header(4243)).unwrap()).unwrap();
    let markerless = other.strip_suffix("# ok\n").unwrap();
    fs::write(folder.join("journal.toml"), markerless).unwrap();

    let mut writer = SessionWriter::new(&root, header(4242));
    writer
        .write(&SessionMessage::Step {
            seconds: 0.5,
            tool: "stub".to_owned(),
            what: "a step".to_owned(),
            op: None,
        })
        .unwrap();

    let step = toml_block(&StepBlock {
        step: vec![StepDoc {
            seconds: 0.5,
            tool: "stub".to_owned(),
            what: "a step".to_owned(),
            op: None,
        }],
    })
    .unwrap();
    let text = fs::read_to_string(folder.join("journal.toml")).unwrap();
    assert_eq!(
        text,
        format!("{head}{step}"),
        "the journal runs from the header through the step's marker"
    );
}

// The adopted journal's output rows give the writer's index one entry
// each: a path's second row (its rewritten output) does not take a
// second index, and a row sharing only the tool or only the path is a
// new entry.
// ST-REP-10
#[test]
fn adoption_keeps_one_index_per_tool_and_path() {
    let dir = TestDir::new("session_adopt_dedupe");
    let root = dir.path().join("sessions");
    let mut first = SessionWriter::new(&root, header(4242));
    for (tool, path, bytes) in [
        ("stub", "C:/Data/out/a.bin", &b"A_FIRST"[..]),
        ("stub", "C:/Data/out/a.bin", &b"A_SECOND"[..]),
        ("stub", "C:/Data/out/b.bin", &b"B"[..]),
        ("other", "C:/Data/out/a.bin", &b"OTHER_A"[..]),
    ] {
        first
            .write(&SessionMessage::Output {
                tool: tool.to_owned(),
                path: Path::new(path).to_path_buf(),
                file: SessionFile::Raw(Arc::from(bytes)),
            })
            .unwrap();
    }

    let mut second = SessionWriter::new(&root, header(4242));
    second.end(SessionEnd::Closed).unwrap();
    assert_eq!(
        second.outputs,
        [
            (
                "stub".to_owned(),
                Path::new("C:/Data/out/a.bin").to_path_buf()
            ),
            (
                "stub".to_owned(),
                Path::new("C:/Data/out/b.bin").to_path_buf()
            ),
            (
                "other".to_owned(),
                Path::new("C:/Data/out/a.bin").to_path_buf()
            ),
        ],
        "the path's second row keeps its one index"
    );
}

// A journal left with half a block past its last marker is cut back
// there on adoption: the second writer's step lands where the
// fragment sat and the bundle reads every whole block and it.
#[test]
fn adoption_cuts_the_journal_back_to_its_last_marker() {
    let dir = TestDir::new("session_adopt_cut");
    let root = dir.path().join("sessions");
    let mut first = SessionWriter::new(&root, header(4242));
    first
        .write(&SessionMessage::Step {
            seconds: 0.5,
            tool: "stub".to_owned(),
            what: "the first writer's step".to_owned(),
            op: None,
        })
        .unwrap();
    let folder = root.join("2026-11-21-093015-4242");
    // The fragment a monitor dying mid-block would leave: a `[[step]]`
    // and a cut `what` line with no marker after them.
    fs::OpenOptions::new()
        .append(true)
        .open(folder.join("journal.toml"))
        .unwrap()
        .write_all(b"[[step]]\nwhat = \"cut")
        .unwrap();

    let mut second = SessionWriter::new(&root, header(4242));
    second
        .write(&SessionMessage::Step {
            seconds: 1.0,
            tool: "stub".to_owned(),
            what: "the second writer's step".to_owned(),
            op: None,
        })
        .unwrap();

    let bundle = folder_bundle(dir.path(), &folder, None);
    let whats: Vec<&str> = bundle.steps.iter().map(|step| step.what.as_str()).collect();
    assert_eq!(
        whats,
        ["the first writer's step", "the second writer's step"],
        "the whole blocks and the new step, the fragment gone"
    );
}

// A writer whose first call is `end` adopts the folder another
// writer left: its `[end]` lands in it.
// ST-REP-10
#[test]
fn an_end_before_any_write_adopts_the_folder_and_ends_it() {
    let dir = TestDir::new("session_end_adopt");
    let root = dir.path().join("sessions");
    let mut first = SessionWriter::new(&root, header(4242));
    first
        .write(&SessionMessage::Step {
            seconds: 0.5,
            tool: "stub".to_owned(),
            what: "the first writer's step".to_owned(),
            op: None,
        })
        .unwrap();

    let mut second = SessionWriter::new(&root, header(4242));
    second.end(SessionEnd::Closed).unwrap();

    let folder = root.join("2026-11-21-093015-4242");
    let (text, doc) = journal(&folder);
    assert_eq!(doc["end"]["how"].as_str(), Some("closed"), "{text}");
    assert_eq!(doc["step"].as_array().unwrap().len(), 1, "{text}");
}

// A journal already holding `[end]` keeps it on adoption: `end`
// writes no second one — two `[end]` tables would not parse — and
// the first `how` stands.
// ST-REP-10
#[test]
fn an_adopted_end_counts_as_the_first() {
    let dir = TestDir::new("session_end_twice");
    let root = dir.path().join("sessions");
    let mut first = SessionWriter::new(&root, header(4242));
    first
        .write(&SessionMessage::Step {
            seconds: 0.5,
            tool: "stub".to_owned(),
            what: "the first writer's step".to_owned(),
            op: None,
        })
        .unwrap();
    first.end(SessionEnd::Closed).unwrap();

    let mut second = SessionWriter::new(&root, header(4242));
    second.end(SessionEnd::Ended).unwrap();

    let folder = root.join("2026-11-21-093015-4242");
    let (text, doc) = journal(&folder);
    assert_eq!(
        text.matches("\n[end]\n").count(),
        1,
        "the adopted [end] stands alone: {text}"
    );
    assert_eq!(doc["end"]["how"].as_str(), Some("closed"), "{text}");
    let bundle = folder_bundle(dir.path(), &folder, None);
    assert_eq!(bundle.steps.len(), 1, "the journal still parses");
}

// `started` keeps its own time zone through the pipe: a +01:00
// header reads back at +01:00, not at the reader's zone.
#[test]
fn the_headers_started_keeps_its_time_zone() {
    let mut written = header(4242);
    written.started = jiff::civil::date(2026, 11, 21)
        .at(9, 30, 15, 0)
        .to_zoned(jiff::tz::TimeZone::fixed(jiff::tz::offset(1)))
        .unwrap();
    let mut bytes = Vec::new();
    write_frame(&mut bytes, &SessionFrame::Header(written)).unwrap();

    let Some(SessionFrame::Header(read)) = read_frame(&mut &bytes[..]).unwrap() else {
        panic!("the header frame did not read back")
    };
    assert_eq!(
        read.started.to_string(),
        "2026-11-21T09:30:15+01:00[+01:00]"
    );
}

// A packed input and output survive the pipe: the `packed` table in
// the frame's TOML, the packed form as the body's raw part, both
// kinds reading back with the file's own size and SHA-256.
#[test]
fn a_packed_input_and_output_survive_the_pipe() {
    let file = |packed: &'static [u8]| SessionFile::Packed {
        packed: Arc::from(packed),
        size: 14,
        sha256: sha256(b"THE_FILE_BYTES"),
    };
    let frames = [
        SessionFrame::Message(SessionMessage::Input {
            tool: "stub".to_owned(),
            path: Path::new("C:/Data/in/EDIT00000000").to_path_buf(),
            file: file(b"PACKED_IN"),
        }),
        SessionFrame::Message(SessionMessage::Output {
            tool: "stub".to_owned(),
            path: Path::new("C:/Data/out/EDIT00000000").to_path_buf(),
            file: file(b"PACKED_OUT"),
        }),
    ];
    let mut bytes = Vec::new();
    for frame in &frames {
        write_frame(&mut bytes, frame).unwrap();
    }

    let mut input = &bytes[..];
    for written in &frames {
        let read = read_frame(&mut input)
            .unwrap()
            .expect("a frame was written");
        assert_frame_eq(&read, written);
    }
    assert!(
        read_frame(&mut input).unwrap().is_none(),
        "the frames' end is `None`"
    );
}

/// `header`'s `started` moved to `hh:mm:ss` of the same day, so two
/// tests' folders sort by it.
fn header_at(pid: u32, hour: i8, minute: i8, second: i8) -> SessionHeader {
    SessionHeader {
        started: jiff::civil::date(2026, 11, 21)
            .at(hour, minute, second, 0)
            .to_zoned(jiff::tz::TimeZone::UTC)
            .unwrap(),
        ..header(pid)
    }
}

/// `session`'s folder's name.
fn session_name(session: &EarlierSession) -> String {
    session
        .folder
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

// Every session-named folder is listed newest first, each field from
// the folder: the start from the name, the first `[[input]]` row's
// file name, the newest `outputs/` file's modification time and
// `[end]`. A folder not named like a session, a session-named file
// and a journal that does not parse are left out, and `own` names
// the window's own, which the list never holds.
#[test]
fn earlier_sessions_lists_each_kept_session_newest_first() {
    let dir = TestDir::new("earlier_sessions");
    let root = dir.path().join("sessions");
    let input = |tool: &str, path: &str, bytes: &'static [u8]| SessionMessage::Input {
        tool: tool.to_owned(),
        path: Path::new(path).to_path_buf(),
        file: SessionFile::Raw(Arc::from(bytes)),
    };

    // 09:30:15 — `closed`, an input and an output.
    let mut writer = SessionWriter::new(&root, header_at(4242, 9, 30, 15));
    for message in [
        input("stub", "C:/Data/in/EDIT00000000", b"INPUT"),
        SessionMessage::Output {
            tool: "stub".to_owned(),
            path: Path::new("C:/Data/out/EDIT00000000").to_path_buf(),
            file: SessionFile::Raw(Arc::from(&b"OUTPUT"[..])),
        },
    ] {
        writer.write(&message).unwrap();
    }
    writer.end(SessionEnd::Closed).unwrap();

    // 09:31:15 — `crashed`, an input and no output.
    let mut writer = SessionWriter::new(&root, header_at(4243, 9, 31, 15));
    writer
        .write(&input("stub", "C:/Data/in/EDIT00000001", b"INPUT_B"))
        .unwrap();
    writer.end(SessionEnd::Crashed).unwrap();

    // 09:32:15 — no `[end]`, as a session still open or a writer that
    // died with the window; a step alone, so no input or output.
    let mut writer = SessionWriter::new(&root, header_at(4244, 9, 32, 15));
    writer
        .write(&SessionMessage::Step {
            seconds: 0.0,
            tool: "stub".to_owned(),
            what: "a step".to_owned(),
            op: None,
        })
        .unwrap();

    // Left out: a folder not named like a session, a session-named
    // plain file, and a session name whose journal does not parse.
    fs::create_dir_all(root.join("notes")).unwrap();
    fs::write(root.join("2026-11-21-095015-4246"), "a file").unwrap();
    fs::create_dir_all(root.join("2026-11-21-094015-4245")).unwrap();
    fs::write(
        root.join("2026-11-21-094015-4245/journal.toml"),
        "not a journal [[[",
    )
    .unwrap();

    let sessions = earlier_sessions(&root, None);
    assert_eq!(sessions.len(), 3, "the three whole folders only");
    let names: Vec<String> = sessions.iter().map(session_name).collect();
    assert_eq!(
        names,
        [
            "2026-11-21-093215-4244",
            "2026-11-21-093115-4243",
            "2026-11-21-093015-4242"
        ],
        "newest first"
    );
    let [unknown, crashed, closed] = &sessions[..] else {
        panic!("three sessions")
    };
    assert_eq!(
        unknown.started,
        jiff::civil::date(2026, 11, 21).at(9, 32, 15, 0)
    );
    assert_eq!(unknown.opened, None, "no input row");
    assert_eq!(unknown.wrote, None, "no file under outputs/");
    assert_eq!(unknown.ended, None, "no [end]");
    assert_eq!(crashed.opened.as_deref(), Some("EDIT00000001"));
    assert_eq!(crashed.wrote, None);
    assert_eq!(crashed.ended, Some(SessionEnd::Crashed));
    assert_eq!(closed.opened.as_deref(), Some("EDIT00000000"));
    let wrote = fs::metadata(root.join("2026-11-21-093015-4242/outputs/0-EDIT00000000"))
        .unwrap()
        .modified()
        .unwrap();
    assert_eq!(
        closed.wrote,
        Some(wrote),
        "the newest output's modification time"
    );
    assert_eq!(closed.ended, Some(SessionEnd::Closed));

    // `own` names the window's own: the list holds the other two.
    let sessions = earlier_sessions(&root, Some("2026-11-21-093115-4243"));
    let names: Vec<String> = sessions.iter().map(session_name).collect();
    assert_eq!(names, ["2026-11-21-093215-4244", "2026-11-21-093015-4242"]);
}

/// `read_bundle`'s error on `out` with `rebuild`, as its `{:#}` text
/// (a `Bundle` prints no `Debug`, so `unwrap_err` cannot be asked).
fn refusal(out: &Path, rebuild: impl Fn(&[u8]) -> anyhow::Result<Vec<u8>>) -> String {
    let error = match read_bundle(out, rebuild) {
        Ok(_) => panic!("the rebuilt bundle read"),
        Err(error) => error,
    };
    format!("{error:#}")
}

/// A session folder under `dir` holding one packed input of `file`,
/// ended `Closed`.
fn packed_folder(dir: &TestDir, file: SessionFile) -> PathBuf {
    let root = dir.path().join("sessions");
    let mut writer = SessionWriter::new(&root, header(4242));
    writer
        .write(&SessionMessage::Input {
            tool: "stub".to_owned(),
            path: Path::new("C:/Data/in/EDIT00000000").to_path_buf(),
            file,
        })
        .unwrap();
    writer.end(SessionEnd::Closed).unwrap();
    root.join("2026-11-21-093015-4242")
}

// A packed input is kept as `inputs/0-<name>.packed`, compressed to
// the packed form, its row holding `packed = true` and the file's
// own size and SHA-256. The bundle the folder makes reads it
// through `rebuild` (here the toy pack, the file's first half) and
// hands back the file.
// ST-REP-06
#[test]
fn a_packed_input_is_kept_compressed_and_rebuilt() {
    let dir = TestDir::new("session_packed");
    // The toy pack keeps the file's first half; `rebuild` doubles
    // it back, the halves being equal. Shorter than the file, so a
    // row's `size` holding the packed form's length stands out.
    let raw = b"THE_SAMETHE_SAME".to_vec();
    let form: Vec<u8> = raw[..raw.len() / 2].to_vec();
    let folder = packed_folder(
        &dir,
        SessionFile::Packed {
            packed: form.clone().into(),
            size: raw.len(),
            sha256: sha256(&raw),
        },
    );

    let entry = folder.join("inputs/0-EDIT00000000.packed");
    let mut inflated = Vec::new();
    flate2::read::ZlibDecoder::new(fs::File::open(&entry).unwrap())
        .read_to_end(&mut inflated)
        .unwrap();
    assert_eq!(inflated, form, "the entry inflates to the packed form");

    let (text, doc) = journal(&folder);
    let inputs = doc["input"].as_array().unwrap();
    assert_eq!(inputs[0]["packed"].as_bool(), Some(true), "{text}");
    assert_eq!(
        inputs[0]["size"].as_integer(),
        Some(16),
        "the file's size, not the packed form's 8: {text}"
    );
    assert_eq!(
        inputs[0]["sha256"].as_str(),
        Some(sha256(&raw).as_str()),
        "{text}"
    );
    assert_eq!(
        inputs[0]["entry"].as_str(),
        Some("inputs/0-EDIT00000000.packed"),
        "{text}"
    );

    // `session_bundle` copies the entry as it is; the row's
    // `packed` comes with it.
    let out = dir.path().join("session.zip");
    fs::write(&out, session_bundle(&folder, None).unwrap()).unwrap();
    let journal_text = zip_text(&out, "journal.toml");
    assert!(journal_text.contains("packed = true"), "{journal_text}");

    let bundle = read_bundle(&out, |form: &[u8]| -> anyhow::Result<Vec<u8>> {
        Ok(form.repeat(2))
    })
    .unwrap();
    assert_eq!(bundle.inputs[0].bytes, raw, "the rebuilt file");
}

// A `rebuild` whose output is not the kept file is refused naming
// the entry — the rebuilt bytes take the row's size and SHA-256
// checks like a raw entry's do — and one that fails is refused the
// same way, its error beside the entry's name.
#[test]
fn a_rebuilt_entry_mismatching_its_row_is_refused() {
    let dir = TestDir::new("session_bad_rebuild");
    let raw = b"THE_FILE_BYTES".to_vec();
    let form: Vec<u8> = raw.iter().rev().copied().collect();
    let folder = packed_folder(
        &dir,
        SessionFile::Packed {
            packed: form.into(),
            size: raw.len(),
            sha256: sha256(&raw),
        },
    );
    let out = dir.path().join("session.zip");
    fs::write(&out, session_bundle(&folder, None).unwrap()).unwrap();

    // The same size as the row's, so the SHA-256 is what differs.
    let text = refusal(&out, |_| Ok(vec![0; 14]));
    assert!(text.contains("rebuilt"), "{text}");
    assert!(text.contains("SHA-256"), "{text}");
    assert!(
        text.contains("inputs/0-EDIT00000000.packed"),
        "the refusal names the entry: {text}"
    );
    // A rebuild of the wrong length: both sizes named.
    let text = refusal(&out, |_| Ok(vec![0; 7]));
    assert!(
        text.contains("rebuilt is 7 bytes, the journal says 14"),
        "{text}"
    );
    // A rebuild that fails: the entry named beside the error.
    let text = refusal(&out, |_| Err(anyhow::anyhow!("no such form")));
    assert!(text.contains("cannot rebuild"), "{text}");
    assert!(
        text.contains("inputs/0-EDIT00000000.packed"),
        "the refusal names the entry: {text}"
    );
}
