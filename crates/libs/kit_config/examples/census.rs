//! The kit configs' census, run by `just kit-config-census`: every kit config
//! the Everything index finds on the machine, decoded by `kit_config` itself,
//! one `outcome<TAB>size<TAB>path` row each in the outcomes TSV, then a tally
//! of the values real configs carry where the decoder tells cases apart.
//!
//! Usage: `census <outcomes.tsv> <list.txt>... [--classes <classes.tsv>]`,
//! each list file holding one absolute path a line (`list_files.py`'s output).
//! A `.bin` file whose name contains `UniformParameter` is a `uniparam`
//! container whose 120-byte entries are the configs; any other file is one
//! loose config, WESYS-wrapped or raw.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use kit_config::{KitConfig, LongSleeves, ShortSleeves, validate};
use pes_version::PesVersion;

const USAGE: &str = "usage: census <outcomes.tsv> <list.txt>... [--classes <classes.tsv>]";

/// One (variant, value) pair's tally across every config carrying it.
#[derive(Default)]
struct VariantRow {
    count: usize,
    distinct: BTreeSet<Vec<u8>>,
    classes: BTreeMap<usize, ClassTally>,
    examples: Vec<String>,
}

/// One class's share of a variant row.
#[derive(Default)]
struct ClassTally {
    count: usize,
    distinct: BTreeSet<Vec<u8>>,
}

type Tally = BTreeMap<(String, String), VariantRow>;

/// What the run saw overall and per class.
#[derive(Default)]
struct Stats {
    files: usize,
    configs: usize,
    distinct: BTreeSet<Vec<u8>>,
    classes: Vec<ClassStats>,
}

/// One class's totals.
#[derive(Default)]
struct ClassStats {
    name: String,
    files: usize,
    configs: usize,
    distinct: BTreeSet<Vec<u8>>,
}

/// The `--classes` table: `(class, normalized prefix)` rows, first match wins.
struct Classifier {
    rows: Vec<(String, String)>,
    /// The class a path matching no row gets: `all` without a classes file,
    /// `other` with one.
    fallback: &'static str,
}

impl Classifier {
    /// Every path in class `all` (no `--classes` given).
    fn all() -> Self {
        Classifier {
            rows: Vec::new(),
            fallback: "all",
        }
    }

    /// Parses the file's text: `class<TAB>path prefix` rows, `#` comments and
    /// blank lines skipped. A row with no tab is refused, not skipped: an
    /// editor that turns tabs into spaces would otherwise put every path in
    /// `other` without a word.
    fn parse(text: &str) -> Result<Self, String> {
        let mut rows = Vec::new();
        for (number, line) in text.lines().enumerate() {
            let line = line.strip_suffix('\r').unwrap_or(line);
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((class, prefix)) = line.split_once('\t') else {
                return Err(format!("line {} has no tab: {line}", number + 1));
            };
            rows.push((class.trim().to_string(), normalize(prefix.trim())));
        }
        Ok(Classifier {
            rows,
            fallback: "other",
        })
    }

    /// The path's class: the first row whose normalized prefix it starts
    /// with, else the fallback.
    fn class_of(&self, path: &str) -> &str {
        let path = normalize(path);
        for (class, prefix) in &self.rows {
            if path.starts_with(prefix) {
                return class;
            }
        }
        self.fallback
    }
}

/// `\` to `/`, lowercased: how paths and prefixes compare.
fn normalize(path: &str) -> String {
    path.replace('\\', "/").to_lowercase()
}

/// Reads the `--classes` file; the error says what the file holds.
fn load_classes(path: &Path) -> Result<Classifier, String> {
    let refusal = |why: String| {
        format!(
            "--classes file {} {why}; it holds one \
             `class<TAB>path prefix` row a line, `#` comment and blank lines \
             skipped, prefixes compared case-insensitively with `\\` read as `/`, \
             the first matching row winning and no match `other`",
            path.display()
        )
    };
    let text =
        std::fs::read_to_string(path).map_err(|e| refusal(format!("could not be read ({e})")))?;
    Classifier::parse(&text).map_err(refusal)
}

/// One run's tally, stats and row writer.
struct Census<W: Write> {
    tally: Tally,
    stats: Stats,
    out: W,
}

impl<W: Write> Census<W> {
    fn new(out: W) -> Self {
        Census {
            tally: Tally::new(),
            stats: Stats::default(),
            out,
        }
    }

    /// The class's stats index, adding the class on first sight.
    fn class_index(&mut self, name: &str) -> usize {
        if let Some(index) = self
            .stats
            .classes
            .iter()
            .position(|class| class.name == name)
        {
            return index;
        }
        self.stats.classes.push(ClassStats {
            name: name.to_string(),
            ..ClassStats::default()
        });
        self.stats.classes.len() - 1
    }

    /// One listed path: read it, then dispatch on container or loose.
    fn file(&mut self, path: &str, classes: &Classifier) -> std::io::Result<()> {
        self.stats.files += 1;
        let class = classes.class_of(path);
        let class_index = self.class_index(class);
        self.stats.classes[class_index].files += 1;
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                return self.row(&format!("unreadable: {:?}", error.kind()), 0, path);
            }
        };
        let name = Path::new(path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        // The fixtures and cup copies carry the container's name inside a
        // longer file name (`konami_pes21_UniformParameter.bin`), so the check
        // is "contains". The `.bin` ending keeps a screenshot or note named
        // after the container (`...UniformParameter.bin@smallest.png`) on the
        // loose path, where it reads as the non-config it is.
        let lower = name.to_lowercase();
        if lower.contains("uniformparameter") && lower.ends_with(".bin") {
            self.container(path, &bytes, class)
        } else {
            self.loose(path, &bytes, bytes.len(), class)
        }
    }

    /// A container file: each 120-byte entry is a config named
    /// `<path>#<entry>`; an entry of any other length is tallied per length,
    /// never an error.
    fn container(&mut self, path: &str, bytes: &[u8], class: &str) -> std::io::Result<()> {
        match uniparam::UniformParameter::read(bytes) {
            Err(error) => self.row(&format!("container error: {error}"), bytes.len(), path),
            Ok(container) => {
                for (name, content) in container.entries() {
                    let label = format!("{path}#{name}");
                    if content.len() == 120 {
                        self.config(&label, content, content.len(), None, class)?;
                    } else {
                        self.other_entry(&label, content, class)?;
                    }
                }
                Ok(())
            }
        }
    }

    /// One loose file: WESYS-wrapped or raw, then one config.
    fn loose(
        &mut self,
        label: &str,
        bytes: &[u8],
        size: usize,
        class: &str,
    ) -> std::io::Result<()> {
        let wrapper = if wezlib::is_wrapped(bytes) {
            "wesys"
        } else {
            "raw"
        };
        self.config(label, bytes, size, Some(wrapper), class)
    }

    /// One container entry that is not 120 bytes: tallied per length.
    fn other_entry(&mut self, label: &str, content: &[u8], class: &str) -> std::io::Result<()> {
        let class_index = self.class_index(class);
        let row = self
            .tally
            .entry((
                "other_entry".to_string(),
                format!("{} bytes", content.len()),
            ))
            .or_default();
        row.count += 1;
        row.distinct.insert(content.to_vec());
        let class_tally = row.classes.entry(class_index).or_default();
        class_tally.count += 1;
        class_tally.distinct.insert(content.to_vec());
        note_example(row, label);
        Ok(())
    }

    /// One kit config's bytes: decode, round-trip check, row and variants.
    /// `wrapper` is `Some` for loose files (the bytes may be WESYS-wrapped)
    /// and `None` for container entries, which are never wrapped one by one.
    fn config(
        &mut self,
        label: &str,
        bytes: &[u8],
        size: usize,
        wrapper: Option<&str>,
        class: &str,
    ) -> std::io::Result<()> {
        let class_index = self.class_index(class);
        let config = match KitConfig::decode(bytes, PesVersion::Pes21) {
            Ok(config) => config,
            Err(error) => {
                return self.row(&format!("decode error: {error}"), size, label);
            }
        };
        // A decoded config's bytes unwrap to exactly 120, so this cannot fail.
        let unwrapped = wezlib::decompress_if_wrapped(bytes)
            .expect("a decoded config's bytes decompress to 120");
        let encoded = config.encode(PesVersion::Pes21);
        let outcome = match first_difference(&encoded, unwrapped.as_ref()) {
            Some(at) => format!("round trip differs at {at}"),
            None => "ok".to_string(),
        };
        self.row(&outcome, size, label)?;

        let content = unwrapped.into_owned();
        self.stats.configs += 1;
        self.stats.distinct.insert(content.clone());
        let class_stats = &mut self.stats.classes[class_index];
        class_stats.configs += 1;
        class_stats.distinct.insert(content.clone());
        for (variant, value) in variants(&config, wrapper) {
            self.variant(variant, value, &content, label, class_index);
        }
        Ok(())
    }

    /// Counts one (variant, value) pair a config carries.
    fn variant(
        &mut self,
        variant: String,
        value: String,
        content: &[u8],
        label: &str,
        class_index: usize,
    ) {
        let row = self.tally.entry((variant, value)).or_default();
        row.count += 1;
        row.distinct.insert(content.to_vec());
        let class_tally = row.classes.entry(class_index).or_default();
        class_tally.count += 1;
        class_tally.distinct.insert(content.to_vec());
        note_example(row, label);
    }

    /// Appends one `outcome<TAB>size<TAB>path` row to the outcomes TSV.
    fn row(&mut self, outcome: &str, size: usize, label: &str) -> std::io::Result<()> {
        writeln!(self.out, "{outcome}\t{size}\t{label}")
    }
}

/// The offset of the first byte `encoded` and `original` differ at.
fn first_difference(encoded: &[u8], original: &[u8]) -> Option<usize> {
    encoded
        .iter()
        .zip(original.iter())
        .position(|(a, b)| a != b)
}

/// Keeps a variant row's three shortest example paths, shortest first.
fn note_example(row: &mut VariantRow, label: &str) {
    if row.examples.iter().any(|example| example == label) {
        return;
    }
    row.examples.push(label.to_string());
    row.examples
        .sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
    row.examples.truncate(3);
}

/// The (variant, value) pairs one decoded config carries.
fn variants(config: &KitConfig, wrapper: Option<&str>) -> BTreeSet<(String, String)> {
    let mut out = BTreeSet::new();
    let mut add = |variant: &str, value: String| {
        out.insert((variant.to_string(), value));
    };
    if let Some(wrapper) = wrapper {
        add("wrapper", wrapper.to_string());
    }
    add(
        "short_sleeves",
        match config.shirt.short_sleeves {
            ShortSleeves::Normal => "normal".to_string(),
            ShortSleeves::CutOut => "cut-out".to_string(),
            ShortSleeves::Raw(value) => format!("raw {value}"),
        },
    );
    add(
        "long_sleeves",
        match config.shirt.long_sleeves {
            LongSleeves::Normal => "normal".to_string(),
            LongSleeves::UndershirtOnly => "undershirt-only".to_string(),
            LongSleeves::Raw(value) => format!("raw 0x{value:02x}"),
        },
    );
    if !matches!(config.shirt.model, 144 | 160 | 176) {
        add("shirt_model", config.shirt.model.to_string());
    }
    match (config.shirt.collar == 0, config.shirt.winter_collar == 0) {
        (true, true) => add("collar_zero", "both".to_string()),
        (true, false) => add("collar_zero", "collar".to_string()),
        (false, true) => add("collar_zero", "winter_collar".to_string()),
        (false, false) => {}
    }
    for offset in config.unknown.keys() {
        add("unknown_bits", format!("0x{offset:02x}"));
    }
    if config.name.y > 33 {
        add("name_y_over_33", config.name.y.to_string());
    }
    if config.shirt.pattern >= 12 {
        add("pattern_12_up", config.shirt.pattern.to_string());
    }
    if let Some(names) = &config.source_texture_names {
        let used = names
            .iter()
            .filter(|name| name.iter().any(|byte| *byte != 0))
            .count();
        add("textures", used.to_string());
    }
    for finding in validate(config, PesVersion::Pes21) {
        add("finding", finding.code.to_string());
    }
    out
}

/// Prints the variant tally and the totals after the run.
fn print_tally(
    tally: &Tally,
    stats: &Stats,
    classes_path: Option<&str>,
    out: &mut impl Write,
) -> std::io::Result<()> {
    match classes_path {
        Some(path) => writeln!(out, "classes: {path}")?,
        None => writeln!(out, "classes: all (no --classes file)")?,
    }
    writeln!(
        out,
        "variant\tvalue\tconfigs\tdistinct\texamples\tper-class"
    )?;
    let mut order: Vec<usize> = (0..stats.classes.len()).collect();
    order.sort_by(|&a, &b| stats.classes[a].name.cmp(&stats.classes[b].name));
    for ((variant, value), row) in tally {
        let examples = row.examples.join(" | ");
        let per_class = order
            .iter()
            .map(|&index| {
                let name = &stats.classes[index].name;
                let (count, distinct) = row
                    .classes
                    .get(&index)
                    .map_or((0, 0), |tally| (tally.count, tally.distinct.len()));
                format!("{name}={count}/{distinct}")
            })
            .collect::<Vec<_>>()
            .join(";");
        writeln!(
            out,
            "{variant}\t{value}\t{}\t{}\t{examples}\t{per_class}",
            row.count,
            row.distinct.len()
        )?;
    }
    writeln!(
        out,
        "total\tfiles={}\tconfigs={}\tdistinct={}",
        stats.files,
        stats.configs,
        stats.distinct.len()
    )?;
    for &index in &order {
        let class = &stats.classes[index];
        writeln!(
            out,
            "class\t{}\tfiles={}\tconfigs={}\tdistinct={}",
            class.name,
            class.files,
            class.configs,
            class.distinct.len()
        )?;
    }
    Ok(())
}

#[expect(clippy::print_stderr, reason = "a census run's errors go to stderr")]
fn main() -> ExitCode {
    match run_main() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run_main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut classes_path = None;
    let mut positional = Vec::new();
    let mut index = 0;
    while index < args.len() {
        if args[index] == "--classes" {
            index += 1;
            let Some(path) = args.get(index) else {
                return Err(USAGE.to_string());
            };
            classes_path = Some(path.clone());
        } else {
            positional.push(args[index].clone());
        }
        index += 1;
    }
    if positional.len() < 2 {
        return Err(USAGE.to_string());
    }
    let out_path = &positional[0];
    let lists = &positional[1..];

    let classes = match &classes_path {
        Some(path) => load_classes(Path::new(path))?,
        None => Classifier::all(),
    };

    let file = std::fs::File::create(out_path)
        .map_err(|e| format!("cannot write {}: {e}", Path::new(out_path).display()))?;
    let (tally, stats, mut out) = {
        let mut census = Census::new(std::io::BufWriter::new(file));
        for list in lists {
            let text = std::fs::read_to_string(list)
                .map_err(|e| format!("cannot read list file {list}: {e}"))?;
            for line in text.lines() {
                let path = line.strip_suffix('\r').unwrap_or(line);
                if !path.is_empty() {
                    census
                        .file(path, &classes)
                        .map_err(|e| format!("cannot write {out_path}: {e}"))?;
                }
            }
        }
        let Census { tally, stats, out } = census;
        (tally, stats, out)
    };
    out.flush()
        .map_err(|e| format!("cannot write {out_path}: {e}"))?;
    print_tally(
        &tally,
        &stats,
        classes_path.as_deref(),
        &mut std::io::stdout().lock(),
    )
    .map_err(|e| format!("cannot write stdout: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PES21_CONTAINER: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../uniparam/tests/fixtures/konami_pes21_UniformParameter.bin"
    );
    const BLUE_PES18: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/blue_pes18_UniformParameter.bin"
    );
    const BLUE_PES19: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/blue_pes19_UniformParameter.bin"
    );
    const REFEREE: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/konami_pes21_referee_EU_1.bin"
    );
    const TEMPLATE: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/template_XXX_DEF_xxx_realUni.bin"
    );
    const TEMPLATE_BYTES: &[u8] =
        include_bytes!("../tests/fixtures/template_XXX_DEF_xxx_realUni.bin");
    const MODEL144: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/konami_pes21_model144_100_DEF_1st_realUni.bin"
    );
    const GK1ST: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/konami_pes21_100_DEF_GK1st_realUni.bin"
    );
    const COMMUNITY: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/community_715_DEF_1st_realUni.bin"
    );
    const MEMBER: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/member_252_DEF_2nd_realUni.bin"
    );

    /// How many configs carry one (variant, value) pair.
    fn count(tally: &Tally, variant: &str, value: &str) -> usize {
        tally
            .get(&(variant.to_string(), value.to_string()))
            .map_or(0, |row| row.count)
    }

    /// Runs the census over `paths` with no classes file; returns the outcome
    /// rows, the tally and the stats.
    fn census_paths(paths: &[&str]) -> (Vec<String>, Tally, Stats) {
        let classes = Classifier::all();
        let Census { tally, stats, out } = {
            let mut census = Census::new(Vec::new());
            for path in paths {
                census.file(path, &classes).unwrap();
            }
            census
        };
        let text = String::from_utf8(out).unwrap();
        (text.lines().map(str::to_string).collect(), tally, stats)
    }

    #[test]
    fn classes_match_prefixes_after_normalizing() {
        let classes = Classifier::parse(
            "tools\tC:/Data/4cc/Tools/\ncompiled\tc:/data/4cc/cups/\nexports\tC:/Data/4cc/Teams_Main/\n",
        )
        .unwrap();
        // Backslashes and case normalize before the prefix compare.
        assert_eq!(
            classes.class_of(r"C:\Data\4cc\Cups\x\UniformParameter.bin"),
            "compiled"
        );
        // A prefix ends where its text ends: Cupsx is not Cups/.
        assert_eq!(classes.class_of("C:/Data/4cc/Cupsx/x.bin"), "other");
        // The first matching row wins over a later one.
        let first = Classifier::parse("a\tC:/Data/\nb\tC:/Data/4cc/\n").unwrap();
        assert_eq!(first.class_of("C:/Data/4cc/x.bin"), "a");
        // No match is `other`; with no classes file every path is `all`.
        assert_eq!(classes.class_of("D:/elsewhere/x.bin"), "other");
        assert_eq!(Classifier::all().class_of("D:/elsewhere/x.bin"), "all");
    }

    #[test]
    fn a_classes_row_without_a_tab_is_refused() {
        let refused =
            Classifier::parse("# comment\n\ntools\tC:/Data/4cc/Tools/\ncups C:/Data/4cc/Cups/\n");
        assert_eq!(
            refused.err().as_deref(),
            Some("line 4 has no tab: cups C:/Data/4cc/Cups/")
        );
    }

    #[test]
    fn the_pes21_container_counts_its_configs_and_other_entries() {
        let (rows, tally, stats) = census_paths(&[PES21_CONTAINER]);
        assert_eq!(rows.len(), 1372, "{rows:?}");
        assert!(rows.iter().all(|row| row.starts_with("ok\t")), "{rows:?}");
        assert_eq!(stats.files, 1);
        assert_eq!(stats.configs, 1372);
        assert_eq!(count(&tally, "short_sleeves", "raw 3"), 13);
        assert_eq!(count(&tally, "short_sleeves", "normal"), 1323);
        assert_eq!(count(&tally, "short_sleeves", "cut-out"), 36);
        assert_eq!(count(&tally, "other_entry", "96 bytes"), 802);
    }

    #[test]
    fn the_blue_containers_decode_and_each_has_17_unknown_shirt_models() {
        // `lib.rs`'s mass round-trip test says 17 GK configs lie outside
        // 144/160/176; that count is per file, so both files together carry 34.
        for (fixture, expected) in [(BLUE_PES18, 2214), (BLUE_PES19, 2210)] {
            let (rows, tally, _) = census_paths(&[fixture]);
            assert_eq!(rows.len(), expected, "{rows:?}");
            assert!(rows.iter().all(|row| row.starts_with("ok\t")), "{rows:?}");
            let odd_models: usize = tally
                .iter()
                .filter(|((variant, _), _)| variant == "shirt_model")
                .map(|(_, row)| row.count)
                .sum();
            assert_eq!(odd_models, 17, "{fixture}");
        }
    }

    #[test]
    fn a_wrapped_and_a_raw_loose_config_are_one_distinct_config() {
        let raw = std::fs::read(REFEREE).unwrap();
        let wrapped = wezlib::compress(&raw);
        let Census { tally, stats, .. } = {
            let mut census = Census::new(Vec::new());
            census.loose("raw.bin", &raw, raw.len(), "all").unwrap();
            census
                .loose("wrapped.bin", &wrapped, wrapped.len(), "all")
                .unwrap();
            census
        };
        assert_eq!(count(&tally, "wrapper", "raw"), 1);
        assert_eq!(count(&tally, "wrapper", "wesys"), 1);
        assert_eq!(stats.configs, 2);
        assert_eq!(stats.distinct.len(), 1);
    }

    #[test]
    fn failures_are_rows_and_the_run_goes_on() {
        let tag = std::process::id();
        let missing = std::env::temp_dir()
            .join(format!("census_missing_{tag}.bin"))
            .to_string_lossy()
            .into_owned();
        let classes = Classifier::all();
        let Census { out, stats, .. } = {
            let mut census = Census::new(Vec::new());
            census.file(&missing, &classes).unwrap();
            census.loose("short.bin", &[0u8; 119], 119, "all").unwrap();
            census.file(TEMPLATE, &classes).unwrap();
            census
        };
        let text = String::from_utf8(out).unwrap();
        let rows: Vec<&str> = text.lines().collect();
        assert_eq!(rows.len(), 3, "{rows:?}");
        assert_eq!(rows[0], format!("unreadable: NotFound\t0\t{missing}"));
        assert_eq!(
            rows[1],
            "decode error: kit config is 119 bytes, expected 120\t119\tshort.bin"
        );
        assert!(rows[2].starts_with("ok\t"), "{rows:?}");
        // `stats.files` counts `file` calls only: the 119-byte case went
        // through `loose` directly, so it adds a config's row but no file.
        assert_eq!(stats.files, 2);
        assert_eq!(stats.configs, 1);
    }

    #[test]
    fn a_name_y_of_63_round_trips_and_still_counts_over_33() {
        // `name.y` decodes and encodes its six bits whole (0-63) on every
        // version, so a config carrying 63 round-trips; the `name_y_over_33`
        // variant still counts it, as it counts every value over 33.
        let mut bytes = [0u8; 120];
        bytes.copy_from_slice(TEMPLATE_BYTES);
        bytes[0x1C] = (bytes[0x1C] & 0x07) | 0xF8; // name.y low 5 bits = 31
        bytes[0x1D] |= 0x01; // name.y high bit = 1, so name.y = 63
        let config = KitConfig::decode(&bytes, PesVersion::Pes21).unwrap();
        assert_eq!(config.name.y, 63);
        assert_eq!(
            first_difference(&config.encode(PesVersion::Pes21), &bytes),
            None
        );
        let Census { tally, out, .. } = {
            let mut census = Census::new(Vec::new());
            census.loose("high.bin", &bytes, 120, "all").unwrap();
            census
        };
        let text = String::from_utf8(out).unwrap();
        assert_eq!(text, "ok\t120\thigh.bin\n", "{text:?}");
        assert_eq!(count(&tally, "name_y_over_33", "63"), 1);
    }

    #[test]
    fn a_container_that_does_not_read_is_a_row_and_the_run_goes_on() {
        let Census { out, .. } = {
            let mut census = Census::new(Vec::new());
            census
                .container("bad_UniformParameter.bin", &[0u8; 4], "all")
                .unwrap();
            census
                .loose("template.bin", TEMPLATE_BYTES, TEMPLATE_BYTES.len(), "all")
                .unwrap();
            census
        };
        let text = String::from_utf8(out).unwrap();
        let rows: Vec<&str> = text.lines().collect();
        assert_eq!(rows.len(), 2, "{rows:?}");
        assert_eq!(
            rows[0],
            "container error: uniform parameter file is truncated\t4\tbad_UniformParameter.bin"
        );
        assert_eq!(rows[1], "ok\t120\ttemplate.bin");
    }

    #[test]
    fn every_variant_block_is_reached_by_a_fixture() {
        // Expected values come from the fixtures' bytes, not from a run of
        // the census.
        let (_, tally, _) = census_paths(&[TEMPLATE, MODEL144, GK1ST, COMMUNITY, REFEREE, MEMBER]);
        // Byte 0x02 is 0x3E (normal) in five fixtures, 0xBB (undershirt-only)
        // in the model-144 one.
        assert_eq!(count(&tally, "long_sleeves", "normal"), 5);
        assert_eq!(count(&tally, "long_sleeves", "undershirt-only"), 1);
        // The community fixture's winter collar (byte 0x15) is 0, its collar 1.
        assert_eq!(count(&tally, "collar_zero", "winter_collar"), 1);
        assert_eq!(count(&tally, "collar_zero", "both"), 0);
        assert_eq!(count(&tally, "collar_zero", "collar"), 0);
        // The template's byte 0x13 is 0x05, wholly undecoded bits.
        assert_eq!(count(&tally, "unknown_bits", "0x13"), 1);
        // The template's byte 0x24 is 0xDF: pattern 13, the only one >= 12.
        assert_eq!(count(&tally, "pattern_12_up", "13"), 1);
        // Nonzero texture-name fields (bytes 0x28-0x77): template, GK1st and
        // model144 carry 4, the community fixture 3, the referee 1, the
        // member's export 5.
        assert_eq!(count(&tally, "textures", "4"), 3);
        assert_eq!(count(&tally, "textures", "3"), 1);
        assert_eq!(count(&tally, "textures", "1"), 1);
        assert_eq!(count(&tally, "textures", "5"), 1);
        // The referee's short-sleeves bits are 3, a raw value `validate` flags.
        assert_eq!(count(&tally, "finding", "kit_unknown_sleeve_value"), 1);
    }

    #[test]
    fn the_tally_says_where_each_variant_lies() {
        // Class `a` sees the template's bytes twice (its file and a `loose`
        // call on the same bytes) so a per-class count can differ from its
        // distinct count; class `b` sees the referee once.
        let classes = Classifier::parse(&format!("a\t{TEMPLATE}\nb\t{REFEREE}\n")).unwrap();
        let Census { tally, stats, .. } = {
            let mut census = Census::new(Vec::new());
            census.file(TEMPLATE, &classes).unwrap();
            census.file(REFEREE, &classes).unwrap();
            census
                .loose(
                    "template-copy.bin",
                    TEMPLATE_BYTES,
                    TEMPLATE_BYTES.len(),
                    "a",
                )
                .unwrap();
            census
        };
        let mut buf = Vec::new();
        print_tally(&tally, &stats, Some("classes.tsv"), &mut buf).unwrap();
        let text = String::from_utf8(buf).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        // The referee's raw-3 short sleeves: neither of class a's configs
        // carries that value.
        let row = lines
            .iter()
            .find(|line| line.starts_with("short_sleeves\traw 3\t"))
            .unwrap();
        assert!(row.ends_with("\ta=0/0;b=1/1"), "{row}");
        // Every config is wrapper `raw`; class `a` holds the template's
        // bytes twice, so its cell reads count 2 over distinct 1.
        let row = lines
            .iter()
            .find(|line| line.starts_with("wrapper\traw\t"))
            .unwrap();
        assert!(row.contains("\t3\t2\t"), "{row}");
        assert!(row.ends_with("\ta=2/1;b=1/1"), "{row}");
        assert!(
            lines.contains(&"class\ta\tfiles=1\tconfigs=2\tdistinct=1"),
            "{lines:?}"
        );
        assert!(
            lines.contains(&"class\tb\tfiles=1\tconfigs=1\tdistinct=1"),
            "{lines:?}"
        );
        assert!(
            lines.contains(&"total\tfiles=2\tconfigs=3\tdistinct=2"),
            "{lines:?}"
        );
    }
}
