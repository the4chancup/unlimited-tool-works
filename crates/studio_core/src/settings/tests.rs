use super::*;
use crate::shell::test_harness::test_dir;
use pes_version::PesVersion;

fn table(text: &str) -> Table {
    toml::from_str(text).unwrap()
}

#[test]
fn missing_file_loads_as_defaults() {
    let dir = test_dir("settings_missing");
    let loaded = Settings::load(&dir.join("does_not_exist.toml")).unwrap();
    assert_eq!(loaded, Settings::default());
}

#[test]
fn a_settings_path_that_exists_but_is_not_a_file_is_an_error() {
    let dir = test_dir("settings_dir_path");
    // Only a missing file yields the defaults; a folder at the path is a read failure.
    assert!(matches!(
        Settings::load(&dir),
        Err(SettingsError::Io(error)) if error.kind() != io::ErrorKind::NotFound
    ));
}

#[test]
fn save_then_load_round_trips() {
    let mut settings = Settings::default();
    settings.common.pes_version = PesVersion::Pes21;
    settings.common.thread_count = 4;
    settings.common.last_tool = Some("save-editor".to_owned());
    settings.set_tool(
        "compiler",
        table("dt00_overwrite_allow = true\nlabel = 'x'"),
    );

    let dir = test_dir("settings_roundtrip");
    let path = dir.join("settings.toml");
    settings.save(&path).unwrap();
    let loaded = Settings::load(&path).unwrap();
    assert_eq!(loaded, settings);
    assert_eq!(
        fs::read_dir(&dir).unwrap().count(),
        1,
        "no temporary file left behind"
    );
}

// A save replaces the file whole — a sibling temporary renamed over it — so a
// reader that opened the file before a second save still reads the first
// save's text to its end, while the path already holds the second's. A save
// that wrote in place would leave the old handle reading the new text.
#[test]
fn a_save_replaces_the_file_whole() {
    let dir = test_dir("settings_replace_whole");
    let path = dir.join("settings.toml");
    let mut settings = Settings::default();
    settings.common.thread_count = 4;
    settings.save(&path).unwrap();
    let first = fs::read_to_string(&path).unwrap();

    let mut held = fs::File::open(&path).unwrap();
    settings.common.thread_count = 8;
    settings.save(&path).unwrap();

    let mut text = String::new();
    std::io::Read::read_to_string(&mut held, &mut text).unwrap();
    assert_eq!(
        text, first,
        "the handle opened before the second save reads the first save's whole text"
    );
    let fresh = fs::read_to_string(&path).unwrap();
    assert_ne!(fresh, first, "the path holds the second save's text");
    assert_eq!(Settings::parse(&fresh).unwrap().common.thread_count, 8);
}

#[test]
fn concurrent_saves_leave_a_complete_file() {
    let dir = test_dir("settings_concurrent");
    let path = dir.join("settings.toml");
    std::thread::scope(|scope| {
        for thread_count in 1..=8 {
            let path = &path;
            scope.spawn(move || {
                let mut settings = Settings::default();
                settings.common.thread_count = thread_count;
                settings.save(path).unwrap();
            });
        }
    });
    let loaded = Settings::load(&path).unwrap();
    assert!((1..=8).contains(&loaded.common.thread_count));
}

#[test]
fn a_failed_save_leaves_no_tmp_sibling() {
    let dir = test_dir("settings_save_fail");
    // `path` is a directory: the rename over it fails after the .tmp was written.
    let path = dir.join("settings.toml");
    fs::create_dir(&path).unwrap();

    assert!(Settings::default().save(&path).is_err());
    let leftovers: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty(), "no .tmp sibling left behind");
}

// A save edits the file in place: hand-written comments, blank lines and key order survive
// a `last_tool` save.
#[test]
fn save_edits_in_place_and_only_the_changed_line_moves() {
    let dir = test_dir("settings_inplace");
    let path = dir.join("settings.toml");
    let original = "# the member's note about this file\n\
                        [common]\n\
                        # the version to target\n\
                        pes_version = 19\n\
                        thread_count = 4\n\
                        last_tool = \"compiler\"\n\
                        theme = \"dark\"\n\
                        pes_folder_path = '/games/Pro Evolution Soccer 20**'\n\
                        exports_folder_path = \"exports\"\n\
                        memory_cap_percent = 80.0\n\
                        check_for_updates = true\n\
                        \n\
                        [compiler]\n\
                        # its own note\n\
                        label = 'x'\n\
                        dt00_overwrite_allow = true\n";
    fs::write(&path, original).unwrap();

    let mut settings = Settings::load(&path).unwrap();
    settings.common.last_tool = Some("save-editor".to_owned());
    settings.save(&path).unwrap();

    let expected = original.replace("last_tool = \"compiler\"", "last_tool = \"save-editor\"");
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        expected,
        "only the changed line moved"
    );
    assert_eq!(Settings::load(&path).unwrap(), settings);

    // A key the session changed is added where its section ends; one the file
    // lacks and the session did not change stays absent.
    let path = dir.join("settings_missing_key.toml");
    let original = "[common]\n\
                        check_for_updates = true\n\
                        exports_folder_path = \"exports\"\n\
                        memory_cap_percent = 80.0\n\
                        pes_folder_path = '/games/Pro Evolution Soccer 20**'\n\
                        pes_version = 19\n\
                        theme = \"dark\"\n\
                        thread_count = 4\n\
                        \n\
                        [compiler]\n\
                        label = 'x'\n";
    fs::write(&path, original).unwrap();
    let mut settings = Settings::load(&path).unwrap();
    settings.common.last_tool = Some("save-editor".to_owned());
    settings.save(&path).unwrap();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        original.replacen(
            "thread_count = 4\n",
            "thread_count = 4\nlast_tool = \"save-editor\"\n",
            1
        ),
        "the changed key is appended where its section ends"
    );
    assert_eq!(Settings::load(&path).unwrap(), settings);
}

// A section a member wrote inline, under a comment, becomes a `[section]` table on
// save with the comment kept above it: the in-place edit carries the change, so the
// file stays the member's.
#[test]
fn an_inline_section_is_written_as_a_table_keeping_its_comment() {
    let dir = test_dir("settings_inline_section");
    let path = dir.join("settings.toml");
    fs::write(&path, "# my cup settings\ncommon = { pes_version = 21 }\n").unwrap();

    let mut settings = Settings::load(&path).unwrap();
    settings.common.last_tool = Some("save-editor".to_owned());
    settings.save(&path).unwrap();

    let text = fs::read_to_string(&path).unwrap();
    assert!(
        text.starts_with("# my cup settings\n[common]\n"),
        "the comment sits above the table the inline section became: {text}"
    );
    assert_eq!(Settings::load(&path).unwrap(), settings);
}

// A file broken by hand since the session loaded it is written fresh from the session.
#[test]
fn save_writes_fresh_over_a_file_that_does_not_parse() {
    let dir = test_dir("settings_broken_file");
    let path = dir.join("settings.toml");
    let mut settings = Settings::default();
    settings.common.last_tool = Some("save-editor".to_owned());
    fs::write(&path, "[common\npes_version = 21\n").unwrap();

    settings.save(&path).unwrap();

    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        toml::to_string_pretty(&settings.to_table().unwrap()).unwrap()
    );
}

/// A small settings-file template: two leading comments, a `[common]` table whose one
/// key sits under a comment, and a tool table.
const SAVE_TEMPLATE: &str = "# the template's first line\n\
                                 # and its second\n\
                                 \n\
                                 [common]\n\
                                 # the version to target\n\
                                 pes_version = 17\n\
                                 \n\
                                 [compiler]\n\
                                 # the tool's note\n\
                                 label = 'x'\n";

/// The settings `SAVE_TEMPLATE` serves: the defaults but PES 19 and the tool's `label`.
fn templated_settings() -> Settings {
    let mut settings = Settings::default().with_template(SAVE_TEMPLATE);
    settings.common.pes_version = PesVersion::Pes19;
    settings.set_tool("compiler", table("label = 'x'"));
    settings
}

/// Asserts `path` is what `settings`'s save of `SAVE_TEMPLATE` writes: the template's
/// comments kept, the session's values in their place.
fn assert_templated_save(path: &Path, settings: &Settings) {
    let text = fs::read_to_string(path).unwrap();
    assert!(
        text.starts_with("# the template's first line\n# and its second\n"),
        "{text}"
    );
    assert!(
        text.contains("[common]\n# the version to target\npes_version = 19\n"),
        "the template's comments, the session's value: {text}"
    );
    assert!(
        text.contains("[compiler]\n# the tool's note\nlabel = 'x'\n"),
        "{text}"
    );
    let loaded = Settings::load(path).unwrap();
    assert_eq!(loaded.common, settings.common);
    assert_eq!(loaded.tool("compiler"), settings.tool("compiler"));
}

// A save with a template and no file yet writes the template's comments with the
// session's values.
#[test]
fn a_fresh_save_starts_from_the_template() {
    let dir = test_dir("settings_template_fresh");
    let path = dir.join("settings.toml");

    let mut settings = templated_settings();
    settings.save(&path).unwrap();

    assert_templated_save(&path, &settings);
}

// Over a file broken since the session loaded it, the template takes the same place the
// bare values take without one.
#[test]
fn a_file_that_is_not_toml_is_replaced_from_the_template() {
    let dir = test_dir("settings_template_broken");
    let path = dir.join("settings.toml");
    fs::write(&path, "[common\nnot toml").unwrap();

    let mut settings = templated_settings();
    settings.save(&path).unwrap();

    assert_templated_save(&path, &settings);
}

// A file that parses is edited in place, template or not: its own comments stay, and no
// template comment is added.
#[test]
fn a_file_that_parses_is_edited_ignoring_the_template() {
    let dir = test_dir("settings_template_kept");
    let path = dir.join("settings.toml");
    fs::write(
        &path,
        "# the member's own note\n[common]\npes_version = 17\n",
    )
    .unwrap();

    let mut settings = Settings::load(&path).unwrap().with_template(SAVE_TEMPLATE);
    settings.common.pes_version = PesVersion::Pes19;
    settings.save(&path).unwrap();

    let text = fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("# the member's own note\n"), "{text}");
    assert!(text.contains("pes_version = 19\n"), "{text}");
    assert!(
        !text.contains("the template's first line"),
        "the template never touches a file that parses: {text}"
    );
}

// A `key = value` the session turns into a list of tables keeps the comment above
// its key: left where the `key =` line held it, the comment would land inside the
// `[[key]]` header, the edit would not read back and the file would be written
// fresh, without its comments.
#[test]
fn a_key_becoming_a_list_of_tables_keeps_the_comment_above_it() {
    let dir = test_dir("settings_tables_comment");
    let path = dir.join("settings.toml");
    fs::write(
        &path,
        "[save-editor]\n\
             # the saves opened last, newest first\n\
             recent_files = []\n\
             # its own note\n\
             label = 'x'\n",
    )
    .unwrap();

    let mut settings = Settings::load(&path).unwrap();
    let mut tool = settings.tool("save-editor").unwrap().clone();
    tool["recent_files"] = table(
        "recent_files = [{ path = 'a', name = 'A' }, { path = 'b', name = 'B' }]",
    )["recent_files"]
        .clone();
    settings.set_tool("save-editor", tool);
    settings.save(&path).unwrap();

    let text = fs::read_to_string(&path).unwrap();
    assert!(
        text.contains("# the saves opened last, newest first\n"),
        "the comment above the key is kept: {text}"
    );
    assert!(
        text.contains("# its own note\nlabel = 'x'\n"),
        "the other key and its comment are byte for byte: {text}"
    );
    assert_eq!(Settings::load(&path).unwrap(), settings);
}

// A `[k]` table the session turns into a plain value keeps the comment
// above its header, moved back above the `k = ...` line the value
// takes: left on the dropped table's decor the member's note would be
// gone from the file.
#[test]
fn a_table_becoming_a_plain_value_keeps_the_comment_above_it() {
    let dir = test_dir("settings_table_to_value_comment");
    let path = dir.join("settings.toml");
    fs::write(
        &path,
        "[save-editor]\n\
             # the settings the tool keeps\n\
             [save-editor.k]\n\
             x = 1\n",
    )
    .unwrap();

    let mut settings = Settings::load(&path).unwrap();
    let mut tool = settings.tool("save-editor").unwrap().clone();
    tool["k"] = Value::String("plain".to_owned());
    settings.set_tool("save-editor", tool);
    settings.save(&path).unwrap();

    let text = fs::read_to_string(&path).unwrap();
    assert!(
        text.contains("# the settings the tool keeps\nk = \"plain\"\n"),
        "the comment above the table sits above the value it became: {text}"
    );
    assert_eq!(Settings::load(&path).unwrap(), settings);
}

// The way back: a list of tables emptied to `[]` keeps the comment that sat above
// its `[[key]]` header, moved back above the `key =` line.
#[test]
fn an_emptied_list_of_tables_keeps_the_comment_above_its_key() {
    let dir = test_dir("settings_emptied_comment");
    let path = dir.join("settings.toml");
    fs::write(
        &path,
        "[save-editor]\n\
             # its own note\n\
             label = 'x'\n\
             # the saves opened last, newest first\n\
             [[save-editor.recent_files]]\n\
             name = \"A\"\n\
             path = 'a'\n\
             \n\
             [[save-editor.recent_files]]\n\
             name = \"B\"\n\
             path = 'b'\n",
    )
    .unwrap();

    let mut settings = Settings::load(&path).unwrap();
    let mut tool = settings.tool("save-editor").unwrap().clone();
    tool["recent_files"] = Value::Array(Vec::new());
    settings.set_tool("save-editor", tool);
    settings.save(&path).unwrap();

    let text = fs::read_to_string(&path).unwrap();
    assert!(
        text.contains("# the saves opened last, newest first\nrecent_files = []\n"),
        "the comment moved back above the emptied list: {text}"
    );
    assert!(
        text.contains("# its own note\nlabel = 'x'\n"),
        "the other key and its comment are byte for byte: {text}"
    );
    assert_eq!(Settings::load(&path).unwrap(), settings);
}

// The shipped settings file itself: a save that fills `save-editor`'s
// `recent_files` keeps every comment line the file carries.
#[test]
fn the_bundled_settings_keep_every_comment_when_a_recent_save_lands() {
    let dir = test_dir("settings_bundled_comment");
    let path = dir.join("settings.toml");
    const BUNDLED: &str = include_str!("../../../../resources/bundle/data/settings.toml");
    fs::write(&path, BUNDLED).unwrap();

    let mut settings = Settings::load(&path).unwrap();
    let mut tool = settings.tool("save-editor").unwrap().clone();
    tool["recent_files"] = table(
        "recent_files = [{ path = 'a', name = 'A' }, { path = 'b', name = 'B' }]",
    )["recent_files"]
        .clone();
    settings.set_tool("save-editor", tool);
    settings.save(&path).unwrap();

    fn comments_of(text: &str) -> Vec<&str> {
        text.lines()
            .filter(|line| line.trim_start().starts_with('#'))
            .collect()
    }
    let text = fs::read_to_string(&path).unwrap();
    assert_eq!(
        comments_of(&text),
        comments_of(BUNDLED),
        "every comment line of the bundled file: {text}"
    );
    let before_compiler = |text: &str| {
        let save_editor = text.find("[save-editor]").unwrap();
        let compiler = text.find("[compiler]").unwrap();
        text.match_indices("[[save-editor.recent_files]]")
            .all(|(index, _)| save_editor < index && index < compiler)
    };
    assert!(
        before_compiler(&text),
        "the recent saves' headers stand inside [save-editor]: {text}"
    );
    assert_eq!(Settings::load(&path).unwrap(), settings);

    // A second save replaces the non-empty list with another, the old first
    // save last: the comment above the first header survives, and every new
    // table stands inside the section.
    let mut settings = Settings::load(&path).unwrap();
    let mut tool = settings.tool("save-editor").unwrap().clone();
    tool["recent_files"] = table(
        "recent_files = [{ path = 'b', name = 'B' }, { path = 'c', name = 'C' }, \
             { path = 'a', name = 'A' }]",
    )["recent_files"]
        .clone();
    settings.set_tool("save-editor", tool);
    settings.save(&path).unwrap();

    let text = fs::read_to_string(&path).unwrap();
    assert_eq!(
        comments_of(&text),
        comments_of(BUNDLED),
        "every comment line of the bundled file: {text}"
    );
    assert!(before_compiler(&text), "{text}");
    assert_eq!(Settings::load(&path).unwrap(), settings);
}

// A key the file lacks lands at the end of its section's keys, but its tables take
// the section's own position: `written` orders the sections alphabetically, so a
// `[[key]]` inserted under a section that is not the last would render after the
// later sections it sorts behind. At the root a new section renders last.
#[test]
fn an_inserted_table_key_stays_inside_its_section() {
    let dir = test_dir("settings_insert_position");
    let path = dir.join("settings.toml");
    fs::write(
        &path,
        "[common]\n\
             pes_version = 17\n\
             \n\
             [save-editor]\n\
             aatf_ruleset = \"dbc7\"\n\
             \n\
             [compiler]\n\
             multicpk_mode = false\n",
    )
    .unwrap();

    let mut settings = Settings::load(&path).unwrap();
    let mut tool = settings.tool("save-editor").unwrap().clone();
    tool.insert(
            "recent_files".to_owned(),
            table("recent_files = [{ path = 'a', name = 'A' }, { path = 'b', name = 'B' }]")
                ["recent_files"]
                .clone(),
        );
    settings.set_tool("save-editor", tool);
    settings.save(&path).unwrap();

    let text = fs::read_to_string(&path).unwrap();
    let save_editor = text.find("[save-editor]").unwrap();
    let compiler = text.find("[compiler]").unwrap();
    let headers: Vec<_> = text.match_indices("[[save-editor.recent_files]]").collect();
    assert!(
        headers.len() == 2
            && headers
                .iter()
                .all(|(index, _)| save_editor < *index && *index < compiler),
        "both headers inside [save-editor]'s section: {text}"
    );
    assert_eq!(Settings::load(&path).unwrap(), settings);

    // A section the file lacks lands last: `export-upgrader` sorts before
    // `save-editor`, where `written` would put it.
    let mut settings = Settings::load(&path).unwrap();
    settings.set_tool("export-upgrader", Table::new());
    settings.save(&path).unwrap();

    let text = fs::read_to_string(&path).unwrap();
    assert!(
        text.trim_end().ends_with("[export-upgrader]"),
        "the new section renders last: {text}"
    );
    assert_eq!(Settings::load(&path).unwrap(), settings);
}

// A section the file lacks is inserted whole: its own tables take the new position
// with it, at any depth, or `written`'s ordering splits it across the file: a
// `[[save-editor.recent_files]]` above the `[save-editor]` header it belongs to.
// The file needs headers sorting after `save-editor` (`written` is alphabetical)
// for the split to show.
#[test]
fn an_inserted_section_renders_as_one_block() {
    let dir = test_dir("settings_insert_block");
    let path = dir.join("settings.toml");
    fs::write(
        &path,
        "[common]\n\
             pes_version = 17\n\
             \n\
             [export-upgrader]\n\
             \n\
             [ruleset-editor]\n\
             last_folder = \"\"\n\
             \n\
             [compiler]\n\
             multicpk_mode = false\n\
             \n\
             [team-compiler]\n\
             \n\
             [z-section]\n\
             x = 1\n",
    )
    .unwrap();

    let mut settings = Settings::load(&path).unwrap();
    settings.set_tool(
        "save-editor",
        table(
            "aatf_ruleset = 'dbc7'\n\
                   recent_files = [{ path = 'a', name = 'A' }, { path = 'b', name = 'B' }]",
        ),
    );
    settings.save(&path).unwrap();

    let text = fs::read_to_string(&path).unwrap();
    let (section, last_existing) = (
        text.find("[save-editor]").unwrap(),
        text.find("[z-section]").unwrap(),
    );
    let headers: Vec<_> = text.match_indices("[[save-editor.recent_files]]").collect();
    assert_eq!(headers.len(), 2, "{text}");
    assert!(
        headers.iter().all(|(index, _)| section < *index),
        "[save-editor] before both of its tables' headers: {text}"
    );
    assert!(
        last_existing < section,
        "the inserted section and its tables render last: {text}"
    );
    assert_eq!(Settings::load(&path).unwrap(), settings);
}

// The new section's position is one past the file's deepest table, not its last
// top-level one: `[compiler]` inserted into a file whose last section ends in
// `[[save-editor.recent_files]]` tables and a `[save-editor.sub]` table renders
// after all of them.
#[test]
fn an_inserted_section_renders_after_the_files_deepest_table() {
    let dir = test_dir("settings_deepest");
    let path = dir.join("settings.toml");
    fs::write(
        &path,
        "[common]\n\
             pes_version = 17\n\
             \n\
             [save-editor]\n\
             aatf_ruleset = \"dbc7\"\n\
             \n\
             [save-editor.sub]\n\
             x = 1\n\
             \n\
             [[save-editor.recent_files]]\n\
             name = \"A\"\n\
             path = 'a'\n\
             \n\
             [[save-editor.recent_files]]\n\
             name = \"B\"\n\
             path = 'b'\n",
    )
    .unwrap();

    let mut settings = Settings::load(&path).unwrap();
    settings.set_tool("compiler", table("multicpk_mode = false"));
    settings.save(&path).unwrap();

    let text = fs::read_to_string(&path).unwrap();
    let last_header = text.lines().rfind(|line| line.starts_with('[')).unwrap();
    assert_eq!(last_header, "[compiler]", "{text}");
    assert_eq!(Settings::load(&path).unwrap(), settings);
}

// A root `key = {}` line ahead of the sections, turned into `[key]` on save, lands
// after them all: one past the file's last position, not the same position the
// last section already holds (the equal position would sort it before that one,
// the key being earlier in the file).
#[test]
fn an_inline_root_section_becomes_a_header_after_the_last_one() {
    let dir = test_dir("settings_root_inline");
    let path = dir.join("settings.toml");
    fs::write(&path, "x = { a = 1 }\n\n[z-one]\nk = 1\n\n[z-two]\nk = 2\n").unwrap();

    let mut settings = Settings::load(&path).unwrap();
    settings.set_tool("x", table("a = 2"));
    settings.save(&path).unwrap();

    let text = fs::read_to_string(&path).unwrap();
    let last_header = text.lines().rfind(|line| line.starts_with('[')).unwrap();
    assert_eq!(last_header, "[x]", "{text}");
    assert_eq!(Settings::load(&path).unwrap(), settings);
}

// A template that does not parse falls back to the bare values. One that parses but
// holds a shape the file would not (a section written inline, under a comment) is
// edited like any other file: the comment moves above the new table header.
#[test]
fn a_template_that_does_not_parse_falls_back_to_the_values() {
    let dir = test_dir("settings_template_fallback");
    let path = dir.join("settings.toml");

    let mut settings = Settings::default().with_template("[common\nnot toml");
    settings.save(&path).unwrap();

    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        toml::to_string_pretty(&settings.to_table().unwrap()).unwrap()
    );

    // The inline section becomes a `[section]` table under its comment, as in
    // `an_inline_section_is_written_as_a_table_keeping_its_comment`.
    fs::remove_file(&path).unwrap();
    let mut settings =
        Settings::default().with_template("# my cup settings\ncommon = { pes_version = 21 }\n");
    settings.common.last_tool = Some("save-editor".to_owned());
    settings.save(&path).unwrap();

    let text = fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("# my cup settings\n[common]\n"), "{text}");
    assert_eq!(Settings::load(&path).unwrap().common, settings.common);
}

// A tool with no settings keeps an empty table, and a nested table is edited key by key:
// the comment inside it survives a change of its sibling.
#[test]
fn save_writes_an_empty_tool_table_and_edits_a_nested_one_in_place() {
    let dir = test_dir("settings_nested");
    let path = dir.join("settings.toml");
    let original = "[compiler.kits]\n\
                        # kept\n\
                        collar = 3\n\
                        sleeves = 1\n";
    fs::write(&path, original).unwrap();

    let mut settings = Settings::load(&path).unwrap();
    // Set, not filled in as a default: a default is no change and is not written.
    settings.set_tool("export-upgrader", Table::new());
    let mut tool = settings.tool("compiler").unwrap().clone();
    tool["kits"]
        .as_table_mut()
        .unwrap()
        .insert("sleeves".to_owned(), Value::Integer(2));
    settings.set_tool("compiler", tool);
    settings.save(&path).unwrap();

    let text = fs::read_to_string(&path).unwrap();
    assert!(
        text.contains("[compiler.kits]\n# kept\ncollar = 3\nsleeves = 2\n"),
        "the nested table changed in place: {text}"
    );
    assert!(
        text.contains("[export-upgrader]"),
        "the empty table is written: {text}"
    );
    assert_eq!(Settings::load(&path).unwrap(), settings);
}

// A changed value keeps the comment above its key and the one after it: a pick in the
// version selector rewrites `pes_version`, the key a member most likely annotated.
#[test]
fn save_keeps_the_comments_around_a_changed_value() {
    let dir = test_dir("settings_changed_comments");
    let path = dir.join("settings.toml");
    let original = "[common]\n\
                        # the version to target\n\
                        pes_version = 19 # set by hand\n\
                        thread_count = 4\n\
                        theme = \"dark\"\n\
                        pes_folder_path = '/games/Pro Evolution Soccer 20**'\n\
                        exports_folder_path = \"exports\"\n\
                        memory_cap_percent = 80.0\n\
                        check_for_updates = true\n";
    fs::write(&path, original).unwrap();

    let mut settings = Settings::load(&path).unwrap();
    settings.common.pes_version = PesVersion::Pes21;
    settings.save(&path).unwrap();

    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        original.replace("pes_version = 19 #", "pes_version = 21 #"),
        "the comments around the changed value survive"
    );
    assert_eq!(Settings::load(&path).unwrap(), settings);
}

#[test]
fn save_removes_dropped_keys_and_appends_new_sections() {
    let dir = test_dir("settings_inplace_keys");
    let path = dir.join("settings.toml");
    let original = "[common]\n\
                        pes_version = 19\n\
                        thread_count = 0\n\
                        memory_cap_percent = 80.0\n\
                        exports_folder_path = \"exports\"\n\
                        pes_folder_path = '/games/Pro Evolution Soccer 20**'\n\
                        theme = \"dark\"\n\
                        check_for_updates = true\n\
                        last_tool = \"compiler\"\n\
                        \n\
                        [compiler]\n\
                        label = 'x'\n\
                        stale = 1\n";
    fs::write(&path, original).unwrap();

    let mut settings = Settings::load(&path).unwrap();
    settings.set_tool("compiler", table("label = 'x'"));
    settings.set_tool("save-editor", table("speed = 1"));
    settings.save(&path).unwrap();

    let expected = "[common]\n\
                        pes_version = 19\n\
                        thread_count = 0\n\
                        memory_cap_percent = 80.0\n\
                        exports_folder_path = \"exports\"\n\
                        pes_folder_path = '/games/Pro Evolution Soccer 20**'\n\
                        theme = \"dark\"\n\
                        check_for_updates = true\n\
                        last_tool = \"compiler\"\n\
                        \n\
                        [compiler]\n\
                        label = 'x'\n\
                        \n\
                        [save-editor]\n\
                        speed = 1\n";
    assert_eq!(fs::read_to_string(&path).unwrap(), expected);
    assert_eq!(Settings::load(&path).unwrap(), settings);
}

// Two sessions that read the same file: each save writes only the session's own
// changes, and a value the other session changed keeps its new value and its line.
// ST-SET-05
#[test]
fn each_sessions_save_writes_only_its_own_changes() {
    let dir = test_dir("settings_two_sessions");
    let path = dir.join("settings.toml");
    fs::write(
        &path,
        "[common]\n\
             thread_count = 4\n\
             theme = \"dark\"\n\
             \n\
             [compiler]\n\
             label = 'x'\n\
             dt00_overwrite_allow = false\n",
    )
    .unwrap();

    let mut session_a = Settings::load(&path).unwrap();
    let mut session_b = Settings::load(&path).unwrap();
    session_a.common.thread_count = 8;
    let mut tool = session_a.tool("compiler").unwrap().clone();
    tool["dt00_overwrite_allow"] = Value::Boolean(true);
    session_a.set_tool("compiler", tool);
    session_a.save(&path).unwrap();
    let after_a = fs::read_to_string(&path).unwrap();

    session_b.common.theme = Theme::Light;
    session_b.save(&path).unwrap();

    let text = fs::read_to_string(&path).unwrap();
    let loaded = Settings::parse(&text).unwrap();
    assert_eq!(
        loaded.common.thread_count, 8,
        "session A's change kept: {text}"
    );
    assert_eq!(
        loaded.common.theme,
        Theme::Light,
        "session B's change written: {text}"
    );
    assert_eq!(
        loaded.tool("compiler").unwrap()["dt00_overwrite_allow"],
        Value::Boolean(true),
        "{text}"
    );
    // The lines A's save wrote are still there, byte for byte.
    let line = |text: &str, key: &str| {
        text.lines()
            .find(|line| line.starts_with(key))
            .unwrap_or_else(|| panic!("{key} in: {text}"))
            .to_owned()
    };
    assert_eq!(line(&text, "thread_count"), line(&after_a, "thread_count"));
    assert_eq!(
        line(&text, "dt00_overwrite_allow"),
        line(&after_a, "dt00_overwrite_allow")
    );

    // The second session then changes `thread_count` too and saves; the file holds
    // its `thread_count` over the first's.
    session_b.common.thread_count = 2;
    session_b.save(&path).unwrap();
    let loaded = Settings::load(&path).unwrap();
    assert_eq!(loaded.common.thread_count, 2);
    assert_eq!(loaded.common.theme, Theme::Light);
    assert_eq!(
        loaded.tool("compiler").unwrap()["dt00_overwrite_allow"],
        Value::Boolean(true)
    );
}

/// A settings file whose `[common.pes_folders]` table a member wrote by hand, the
/// PES 2019 row under the four-digit year the reader also takes.
const HAND_FOLDER_FILE: &str = "[common]\n\
                                    \n\
                                    [common.pes_folders]\n\
                                    2019 = 'D:\\PES 2019'\n\
                                    21 = 'F:\\PES2021'\n";

// A row the member wrote under the four-digit year reads as the two-digit one, but
// a save writes two digits. A changed row's old spelling must go with the save:
// kept beside the new `19` row it would win the next load, the reader keeping a
// version's later key in key order.
#[test]
fn a_changed_folder_row_drops_its_four_digit_key() {
    let dir = test_dir("settings_year_key_changed");
    let path = dir.join("settings.toml");
    fs::write(&path, HAND_FOLDER_FILE).unwrap();

    let mut settings = Settings::load(&path).unwrap();
    settings
        .common
        .pes_folders
        .insert(PesVersion::Pes19, r"E:\PES 2019".to_owned());
    settings.save(&path).unwrap();

    let (folders, text) = folders_in(&path);
    assert_eq!(
        folders,
        BTreeMap::from([
            (PesVersion::Pes19, r"E:\PES 2019".to_owned()),
            (PesVersion::Pes21, r"F:\PES2021".to_owned()),
        ]),
        "{text}"
    );
    assert!(
        !text.contains("2019 ="),
        "the old-spelling key went with the save: {text}"
    );
}

// The same when the session empties the row: a kept `2019` would read back as the
// row the session removed.
#[test]
fn an_emptied_folder_row_drops_its_four_digit_key() {
    let dir = test_dir("settings_year_key_emptied");
    let path = dir.join("settings.toml");
    fs::write(&path, HAND_FOLDER_FILE).unwrap();

    let mut settings = Settings::load(&path).unwrap();
    settings.common.pes_folders.remove(&PesVersion::Pes19);
    settings.save(&path).unwrap();

    let (folders, text) = folders_in(&path);
    assert_eq!(
        folders,
        BTreeMap::from([(PesVersion::Pes21, r"F:\PES2021".to_owned())]),
        "PES 2019's row is gone: {text}"
    );
}

// A four-digit row whose version the session did not touch is not the session's
// change: it stays in the file exactly as the member wrote it.
#[test]
fn an_untouched_folder_row_keeps_its_four_digit_key() {
    let dir = test_dir("settings_year_key_untouched");
    let path = dir.join("settings.toml");
    fs::write(&path, HAND_FOLDER_FILE).unwrap();

    let mut settings = Settings::load(&path).unwrap();
    settings
        .common
        .pes_folders
        .insert(PesVersion::Pes21, r"G:\PES2021".to_owned());
    settings.save(&path).unwrap();

    let (folders, text) = folders_in(&path);
    assert!(
        text.contains("2019 = 'D:\\PES 2019'"),
        "the member's line is kept byte for byte: {text}"
    );
    assert_eq!(
        folders.get(&PesVersion::Pes21).map(String::as_str),
        Some(r"G:\PES2021"),
        "{text}"
    );
}

// Two sessions changing the same value leave the later save's.
// ST-SET-05
#[test]
fn the_later_save_of_the_same_value_wins() {
    let dir = test_dir("settings_same_value");
    let path = dir.join("settings.toml");
    fs::write(&path, "[common]\nthread_count = 4\ntheme = \"dark\"\n").unwrap();

    let mut session_a = Settings::load(&path).unwrap();
    let mut session_b = Settings::load(&path).unwrap();
    session_a.common.thread_count = 8;
    session_a.save(&path).unwrap();
    session_b.common.thread_count = 2;
    session_b.save(&path).unwrap();

    assert_eq!(Settings::load(&path).unwrap().common.thread_count, 2);
}

// A key one session removed stays removed when the other saves.
// ST-SET-05
#[test]
fn a_key_the_other_session_removed_stays_removed() {
    let dir = test_dir("settings_removed_key");
    let path = dir.join("settings.toml");
    fs::write(
        &path,
        "[common]\n\
             theme = \"dark\"\n\
             \n\
             [compiler]\n\
             label = 'x'\n\
             stale = 1\n",
    )
    .unwrap();

    let mut session_a = Settings::load(&path).unwrap();
    let mut session_b = Settings::load(&path).unwrap();
    session_a.set_tool("compiler", table("label = 'x'"));
    session_a.save(&path).unwrap();
    session_b.common.theme = Theme::Light;
    session_b.save(&path).unwrap();

    let loaded = Settings::load(&path).unwrap();
    assert_eq!(
        loaded.tool("compiler").unwrap(),
        &table("label = 'x'"),
        "`stale` stayed removed"
    );
}

// A key one session added survives the other's save of an unrelated change:
// the second session never saw it, so it is no change of its own.
#[test]
fn a_key_the_other_session_added_survives() {
    let dir = test_dir("settings_added_key");
    let path = dir.join("settings.toml");
    fs::write(
        &path,
        "[common]\ntheme = \"dark\"\n\n[compiler]\nlabel = 'x'\n",
    )
    .unwrap();

    let mut session_a = Settings::load(&path).unwrap();
    let mut session_b = Settings::load(&path).unwrap();
    let mut tool = session_a.tool("compiler").unwrap().clone();
    tool.insert("added".to_owned(), Value::Integer(7));
    session_a.set_tool("compiler", tool);
    session_a.set_tool("save-editor", table("speed = 1"));
    session_a.save(&path).unwrap();
    session_b.common.theme = Theme::Light;
    session_b.save(&path).unwrap();

    let loaded = Settings::load(&path).unwrap();
    assert_eq!(
        loaded.tool("compiler").unwrap()["added"],
        Value::Integer(7),
        "session B's save kept a key it never had"
    );
    assert_eq!(
        loaded.tool("save-editor"),
        Some(&table("speed = 1")),
        "and a section it never had"
    );
}

// A save remembers the session's own values, not the file's: a value another
// session changed stays different from this session's copy, so it is still
// not this session's change at the save after next.
#[test]
fn a_save_remembers_the_sessions_values_not_the_files() {
    let dir = test_dir("settings_remembered");
    let path = dir.join("settings.toml");
    fs::write(&path, "[common]\nthread_count = 4\ntheme = \"dark\"\n").unwrap();

    let mut session_a = Settings::load(&path).unwrap();
    let mut session_b = Settings::load(&path).unwrap();
    session_b.common.check_for_updates = false;
    session_b.save(&path).unwrap();

    session_a.common.theme = Theme::Light;
    session_a.save(&path).unwrap();
    assert!(
        !Settings::load(&path).unwrap().common.check_for_updates,
        "A's save kept B's value"
    );
    session_a.common.thread_count = 60;
    session_a.save(&path).unwrap();
    assert!(
        !Settings::load(&path).unwrap().common.check_for_updates,
        "A's second save still keeps B's value"
    );

    // A writes a key and B then writes another value to it: A's next save must not
    // write A's stale copy back over B's value.
    session_a.common.last_tool = Some("save-editor".to_owned());
    session_a.save(&path).unwrap();
    session_b.common.last_tool = Some("export-upgrader".to_owned());
    session_b.save(&path).unwrap();
    session_a.common.thread_count = 30;
    session_a.save(&path).unwrap();
    assert_eq!(
        Settings::load(&path).unwrap().common.last_tool,
        Some("export-upgrader".to_owned()),
        "A's third save kept B's value"
    );
}

// A failed save leaves the remembered values as they were, so the change is
// still the session's change at the next save that succeeds.
#[test]
fn a_failed_save_keeps_the_change_for_the_next_one() {
    let dir = test_dir("settings_retry");
    let path = dir.join("settings.toml");
    fs::write(&path, "[common]\nthread_count = 4\n").unwrap();
    let mut settings = Settings::load(&path).unwrap();
    settings.common.thread_count = 8;

    // A directory at the path makes the rename fail, as
    // `a_failed_save_leaves_no_tmp_sibling` shows.
    let blocked = dir.join("blocked.toml");
    fs::create_dir(&blocked).unwrap();
    assert!(settings.save(&blocked).is_err());

    settings.save(&path).unwrap();
    assert_eq!(Settings::load(&path).unwrap().common.thread_count, 8);
}

// Settings that came from no file hold nothing to compare against: saved
// over an existing file they write their whole state, as before.
#[test]
fn a_settings_from_no_file_writes_its_whole_state() {
    let dir = test_dir("settings_no_file");
    let path = dir.join("settings.toml");
    fs::write(&path, "# hand note\n[compiler]\nlabel = 'x'\nstale = 1\n").unwrap();

    let mut settings = Settings::default();
    settings.common.thread_count = 8;
    settings.set_tool("compiler", table("label = 'x'"));
    settings.save(&path).unwrap();

    let text = fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("# hand note\n"), "{text}");
    assert_eq!(Settings::load(&path).unwrap(), settings);
}

// A default a tool fills in at start is no change of the session's: a key the file
// lacks, and a section it lacks, changed and saved by one session are not put back
// to their defaults by the other's save.
#[test]
fn a_default_filled_in_at_start_is_not_the_sessions_change() {
    let dir = test_dir("settings_defaults");
    let path = dir.join("settings.toml");
    fs::write(
        &path,
        "[common]\ntheme = \"dark\"\n\n[compiler]\nlabel = 'x'\n",
    )
    .unwrap();
    let compiler = table("label = ''\ndt00_overwrite_allow = false");
    let editor = table("speed = 1");

    let mut session_a = Settings::load(&path).unwrap();
    let mut session_b = Settings::load(&path).unwrap();
    for session in [&mut session_a, &mut session_b] {
        session.merge_defaults("compiler", &compiler);
        session.merge_defaults("save-editor", &editor);
    }
    let mut tool = session_a.tool("compiler").unwrap().clone();
    tool["dt00_overwrite_allow"] = Value::Boolean(true);
    session_a.set_tool("compiler", tool);
    session_a.set_tool("save-editor", table("speed = 3"));
    session_a.save(&path).unwrap();
    session_b.common.theme = Theme::Light;
    session_b.save(&path).unwrap();

    let loaded = Settings::load(&path).unwrap();
    assert_eq!(
        loaded.tool("compiler").unwrap()["dt00_overwrite_allow"],
        Value::Boolean(true),
        "B's default did not undo A's change"
    );
    assert_eq!(loaded.tool("save-editor"), Some(&table("speed = 3")));
    assert_eq!(loaded.common.theme, Theme::Light);
}

// An edit is kept only when it reads back as the values it meant to leave.
#[test]
fn an_edit_that_reads_back_otherwise_or_not_at_all_is_not_kept() {
    let values = table("[common]\nthread_count = 4");
    let good = "# kept\n[common]\nthread_count = 4\n".to_owned();
    assert_eq!(reads_back(good.clone(), &values), Some(good));
    assert_eq!(
        reads_back("[common]\nthread_count = 8\n".to_owned(), &values),
        None,
        "valid TOML holding another value"
    );
    assert_eq!(
        reads_back("[common\n".to_owned(), &values),
        None,
        "not TOML"
    );
}

// Equality is what the settings hold: one loaded from a file equals one built to the
// same values, whatever it remembers of the file, and a difference in the common
// section, a tool's table or the template is a difference.
#[test]
fn settings_compare_by_what_they_hold() {
    let loaded = Settings::parse("[common]\nthread_count = 4\n").unwrap();
    let mut built = Settings::default();
    built.common.thread_count = 4;
    assert_eq!(loaded, built);

    built.common.thread_count = 8;
    assert_ne!(loaded, built, "the common section");
    let mut with_tool = loaded.clone();
    with_tool.set_tool("compiler", table("label = 'x'"));
    assert_ne!(loaded, with_tool, "a tool's table");
    assert_ne!(loaded, loaded.clone().with_template(""), "the template");
}

/// The file at `path` read back: its per-version PES folders and its text.
fn folders_in(path: &Path) -> (BTreeMap<PesVersion, String>, String) {
    let text = fs::read_to_string(path).unwrap();
    (Settings::parse(&text).unwrap().common.pes_folders, text)
}

// A table one side lacks is still merged key by key. `[common.pes_folders]` is left
// out of the file while it is empty, so two sessions that each fill a row start from
// no table at all: the second's row must not replace the first's.
#[test]
fn two_sessions_each_filling_a_folder_row_keep_both() {
    let dir = test_dir("settings_folder_rows");
    let path = dir.join("settings.toml");
    fs::write(&path, "[common]\ntheme = \"dark\"\n").unwrap();

    let mut session_a = Settings::load(&path).unwrap();
    let mut session_b = Settings::load(&path).unwrap();
    let (pes19, pes21) = (r"G:\PES 2019".to_owned(), r"F:\PES2021".to_owned());
    session_a
        .common
        .pes_folders
        .insert(PesVersion::Pes19, pes19.clone());
    session_a.save(&path).unwrap();
    session_b
        .common
        .pes_folders
        .insert(PesVersion::Pes21, pes21.clone());
    session_b.save(&path).unwrap();

    let (folders, text) = folders_in(&path);
    assert_eq!(
        folders,
        BTreeMap::from([(PesVersion::Pes19, pes19), (PesVersion::Pes21, pes21)]),
        "{text}"
    );
}

// The other way round: a session that empties its only row removes that row, not
// the row another session added meanwhile; and with no other row the table goes
// with it, as a file with no per-version folder has none.
#[test]
fn a_session_emptying_its_folder_row_keeps_the_other_sessions_row() {
    let dir = test_dir("settings_folder_emptied");
    let path = dir.join("settings.toml");
    let original = "[common]\ntheme = \"dark\"\n\n[common.pes_folders]\n19 = 'G:\\PES 2019'\n";
    fs::write(&path, original).unwrap();

    let mut session_a = Settings::load(&path).unwrap();
    let mut session_b = Settings::load(&path).unwrap();
    let mut alone = Settings::load(&path).unwrap();
    let pes21 = r"F:\PES2021".to_owned();
    session_a
        .common
        .pes_folders
        .insert(PesVersion::Pes21, pes21.clone());
    session_a.save(&path).unwrap();
    session_b.common.pes_folders.clear();
    session_b.save(&path).unwrap();

    let (folders, text) = folders_in(&path);
    assert_eq!(
        folders,
        BTreeMap::from([(PesVersion::Pes21, pes21)]),
        "{text}"
    );

    fs::write(&path, original).unwrap();
    alone.common.pes_folders.clear();
    alone.save(&path).unwrap();
    let (folders, text) = folders_in(&path);
    assert!(folders.is_empty(), "{text}");
    assert!(
        !text.contains("pes_folders"),
        "no empty table is left: {text}"
    );
}

#[test]
fn missing_common_keys_take_defaults_and_unknown_tool_keys_survive() {
    let loaded =
        Settings::parse("[common]\npes_version = 16\n[refs-arranger]\nfuture = 1\n").unwrap();
    assert_eq!(loaded.common.pes_version, PesVersion::Pes16);
    assert_eq!(
        loaded.common.thread_count,
        CommonSettings::default().thread_count
    );
    assert_eq!(
        loaded.tool("refs-arranger").unwrap()["future"],
        Value::Integer(1)
    );
    assert!(loaded.tool("compiler").is_none());
}

#[test]
fn merge_defaults_fills_missing_keys_only() {
    let mut settings = Settings::default();
    settings.set_tool("tool", table("kept = 1\n[nested]\nkept = 'a'"));
    settings.merge_defaults(
        "tool",
        &table("kept = 99\nadded = 2\n[nested]\nkept = 'z'\nadded = 'b'\n[deep]\nx = 1"),
    );
    let tool = settings.tool("tool").unwrap();
    assert_eq!(tool["kept"], Value::Integer(1));
    assert_eq!(tool["added"], Value::Integer(2));
    assert_eq!(tool["nested"]["kept"], Value::String("a".to_owned()));
    assert_eq!(tool["nested"]["added"], Value::String("b".to_owned()));
    assert_eq!(tool["deep"]["x"], Value::Integer(1));
}

#[test]
fn merge_defaults_creates_the_section() {
    let mut settings = Settings::default();
    settings.merge_defaults("new-tool", &table("a = 1"));
    assert_eq!(settings.tool("new-tool").unwrap()["a"], Value::Integer(1));
}

#[test]
#[should_panic(expected = "not a tool id")]
fn the_common_key_is_not_a_tool_section() {
    Settings::default().set_tool(COMMON_KEY, Table::new());
}

#[test]
fn root_scalar_is_an_error() {
    assert!(matches!(
        Settings::parse("stray = 1"),
        Err(SettingsError::NotASection(key)) if key == "stray"
    ));
}
