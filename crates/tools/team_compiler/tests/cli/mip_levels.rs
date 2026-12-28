//! `compile` and `check` over hand-made mip level files beside a texture: a `<stem>_mipN`,
//! `<stem>_mipN-M` or `<stem>_mipN+` file gives the levels it names to the texture of its
//! stem in the same folder, is never written as a texture of its own, and the deep pass
//! reports the invalid, overlapping and missing-level cases (TC-TEX-26, TC-TEX-27).

use std::collections::BTreeMap;

use dds_convert::{BlockCodec, Decoded, SourceFormat, chain_len, decode, encode_dds, encode_png};
use pes_version::PesVersion;

use crate::common::Sandbox;
use crate::common_links::{model_naming_in, texture_directories};
use crate::compile::{
    cpk_entries, pass_through_settings, pes_settings, pes21_settings, tracer_player_file,
};
use crate::findings_of;
use crate::models::face_package;
use crate::textures::{bc1_dds_levels, hair_model_naming, write_skin_player};

/// A solid-color PNG of `width`x`height`.
fn solid_png(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
    encode_png(&color.repeat((width * height) as usize), width, height).unwrap()
}

/// Writes slot `slot` of `exports/<export>`, the folder `<slot> - A`, as the hair model
/// naming `body` beside each of `files`.
fn write_body_player(sandbox: &Sandbox, export: &str, slot: &str, files: &[(&str, Vec<u8>)]) {
    let player = format!("exports/{export}/Players/{slot} - A");
    sandbox.write(
        &format!("{player}/fcl_hair.fmdl"),
        &hair_model_naming("body.dds"),
    );
    for (name, bytes) in files {
        sandbox.write(&format!("{player}/{name}"), bytes);
    }
}

/// The player's texture home on Fox, the per-player common subfolder, for slot 05.
const PLAYER_BODY: &str = "Asset/model/character/common/714/05 - A/sourceimages/#windx11/body.ftex";

/// The same home on pre-Fox, where a player texture is a `.dds`.
const PLAYER_BODY_DDS: &str =
    "common/character1/model/character/uniform/common/714/05 - A/body.dds";

/// The `Common/` texture home on Fox, for a file of its own stem.
const COMMON_MIP0: &str = "Asset/model/character/common/714/sourceimages/#windx11/body_mip0.ftex";

/// The player's texture home on Fox, for a file of its own stem.
const PLAYER_MIP0: &str =
    "Asset/model/character/common/714/05 - A/sourceimages/#windx11/body_mip0.ftex";

/// The `Common/` texture home on Fox.
const COMMON_BODY: &str = "Asset/model/character/common/714/sourceimages/#windx11/body.ftex";

/// The texture at `path` of a CPK's `entries`, decoded as the format of its extension.
fn decoded(entries: &BTreeMap<String, Vec<u8>>, path: &str) -> Decoded {
    let (_, extension) = path.rsplit_once('.').unwrap();
    decode(
        &entries[path],
        SourceFormat::from_extension(extension).unwrap(),
    )
    .unwrap()
}

/// The directories where the hair model of slot 05's face package, among a CPK's `entries`,
/// looks for the texture `body`, each once.
fn body_directories(entries: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
    let package = face_package(entries);
    let fmdl = package
        .entries()
        .map(|(name, _)| name)
        .find(|name| name.ends_with(".fmdl"))
        .expect("the face package holds a model")
        .to_owned();
    let mut directories = texture_directories(package.get(&fmdl).unwrap(), "body.dds");
    directories.sort();
    directories.dedup();
    directories
}

/// The mean color of mip `level` of `texture`, as `[r, g, b, a]`.
fn level_color(texture: &Decoded, level: usize) -> [u32; 4] {
    let pixels = &texture.mips[level];
    let mut sum = [0u64; 4];
    for px in pixels.as_chunks::<4>().0 {
        for (s, &v) in sum.iter_mut().zip(px) {
            *s += u64::from(v);
        }
    }
    let n = (pixels.len() / 4) as u64;
    std::array::from_fn(|c| ((sum[c] + n / 2) / n) as u32)
}

/// Asserts mip `level`'s mean color is `expected` within block compression's error.
fn assert_level_color(color: [u32; 4], level: usize, expected: [u8; 3], label: &str) {
    for (channel, (&got, want)) in color[..3].iter().zip(expected).enumerate() {
        let diff = got.abs_diff(u32::from(want));
        assert!(
            diff <= 48,
            "{label} level {level} channel {channel}: got {got}, want {want}"
        );
    }
}

/// A BC1 DDS of `width`x`height` with the full mip chain, level `i` solid `colors[i]`, built
/// from rasters so `encode_dds` block-encodes each.
fn bc1_dds_solid_chain(width: u32, height: u32, colors: &[[u8; 4]]) -> Vec<u8> {
    let levels = chain_len(width, height);
    assert_eq!(colors.len(), levels as usize, "one color per level");
    let mut mips = Vec::new();
    for level in 0..levels {
        let w = width.checked_shr(level).unwrap_or(0).max(1);
        let h = height.checked_shr(level).unwrap_or(0).max(1);
        mips.push(colors[level as usize].repeat((w * h) as usize));
    }
    encode_dds(
        &Decoded {
            width,
            height,
            mips,
            blocks: None,
            authored_mips: true,
            uncompressed: false,
        },
        BlockCodec::Bc1,
    )
    .unwrap()
}

/// Completes `exports/<name>` and compiles the sandbox for PES `version`, returning the
/// CPK's entries.
fn compile_entries(sandbox: &Sandbox, name: &str, version: u8) -> BTreeMap<String, Vec<u8>> {
    let pes = PesVersion::from_number(version.into()).unwrap();
    sandbox.complete_for(&format!("exports/{name}"), pes, &[]);
    let settings = pes_settings(sandbox, version);
    let run = sandbox.run(&settings, &["compile", "--no-deploy"]);
    assert_eq!(run.exit_code(), 0, "PES {version}");
    cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"))
}

// TC-TEX-26
#[test]
fn hand_made_mip_levels_reach_the_written_texture() {
    let red = [200, 30, 30];
    let green = [30, 200, 30];
    let blue = [30, 30, 200];
    let red_px = [red[0], red[1], red[2], 255];
    let green_px = [green[0], green[1], green[2], 255];
    let blue_px = [blue[0], blue[1], blue[2], 255];
    let yellow = [220, 190, 20, 255];

    // GIVEN a red 1024x1024 body.png, a green body_mip2.png of 1024x1024, a body_mip4.dds whose
    // top level is green and its smaller ones yellow, and a blue body_mip5+.png of 64x64.
    let sandbox = Sandbox::new("mip_levels_png");
    let export = "co Midcup Mips";
    write_body_player(
        &sandbox,
        export,
        "05",
        &[
            ("body.png", solid_png(1024, 1024, red_px)),
            ("body_mip2.png", solid_png(1024, 1024, green_px)),
            (
                "body_mip4.dds",
                bc1_dds_solid_chain(4, 4, &[green_px, yellow, yellow]),
            ),
            ("body_mip5+.png", solid_png(64, 64, blue_px)),
        ],
    );
    let entries = compile_entries(&sandbox, export, 21);
    let body = decoded(&entries, PLAYER_BODY);
    for level in 0..11 {
        let expected = match level {
            2 | 4 => green,
            5..=10 => blue,
            _ => red,
        };
        assert_level_color(level_color(&body, level), level, expected, "png");
    }
    assert!(
        entries.keys().all(|path| !path.contains("_mip")),
        "a level file is never written as a texture of its own: {:?}",
        entries.keys().collect::<Vec<_>>()
    );

    // GIVEN body.dds with yellow lower levels in place of body.png: its levels 1, 3 and 4
    // are its top level's color, its authored lower levels gone.
    let top = [220, 220, 220, 255];
    let mut colors = vec![top];
    colors.extend(std::iter::repeat_n(yellow, 10));
    let body_dds = bc1_dds_solid_chain(1024, 1024, &colors);
    let sandbox = Sandbox::new("mip_levels_dds");
    write_body_player(
        &sandbox,
        export,
        "05",
        &[
            ("body.dds", body_dds),
            ("body_mip2.png", solid_png(1024, 1024, green_px)),
            ("body_mip5+.png", solid_png(64, 64, blue_px)),
        ],
    );
    let entries = compile_entries(&sandbox, export, 21);
    let body = decoded(&entries, PLAYER_BODY);
    for level in 0..11 {
        let expected = match level {
            2 => green,
            5..=10 => blue,
            _ => [top[0], top[1], top[2]],
        };
        assert_level_color(level_color(&body, level), level, expected, "dds");
    }
}

// TC-TEX-26
#[test]
fn hand_made_mip_levels_reach_a_pre_fox_dds() {
    // The same export as TC-TEX-26's first part on PES 17, where the texture is a `.dds`. One of
    // its level files is a DDS with smaller levels of its own, yellow under a green top one: the
    // level it gives is its top one.
    let yellow = [220, 190, 20, 255];
    let sandbox = Sandbox::new("mip_levels_pes17");
    let export = "co Midcup Mips";
    write_body_player(
        &sandbox,
        export,
        "05",
        &[
            ("body.png", solid_png(1024, 1024, [200, 30, 30, 255])),
            ("body_mip2.png", solid_png(1024, 1024, [30, 200, 30, 255])),
            (
                "body_mip4.dds",
                bc1_dds_solid_chain(4, 4, &[[30, 200, 30, 255], yellow, yellow]),
            ),
        ],
    );
    let entries = compile_entries(&sandbox, export, 17);
    let body = decoded(&entries, PLAYER_BODY_DDS);
    for (level, expected) in [(2, [30, 200, 30]), (3, [200, 30, 30]), (4, [30, 200, 30])] {
        assert_level_color(level_color(&body, level), level, expected, "pes17");
    }
    assert!(
        entries.keys().all(|path| !path.contains("_mip")),
        "a level file is never written as a texture of its own: {:?}",
        entries.keys().collect::<Vec<_>>()
    );
}

// TC-TEX-26
#[test]
fn mip_levels_pair_inside_common_and_inside_a_combined_shared_folder() {
    // GIVEN a red body.png with a green body_mip2.png in Common/, and one with a blue
    // body_mip2.png in Boots/Crocs/, which slot 05 combines with boots of his own: the level 2 of
    // each body is the one beside it.
    let sandbox = Sandbox::new("mip_levels_common");
    let export = "co Midcup Common Mips";
    sandbox.write(
        &format!("exports/{export}/Common/body.png"),
        &solid_png(256, 256, [200, 30, 30, 255]),
    );
    sandbox.write(
        &format!("exports/{export}/Common/body_mip2.png"),
        &solid_png(256, 256, [30, 200, 30, 255]),
    );
    write_body_player(
        &sandbox,
        export,
        "05",
        &[
            ("boots.fmdl", tracer_player_file("boots.fmdl")),
            ("Crocs.boots", Vec::new()),
        ],
    );
    let crocs = format!("exports/{export}/Boots/Crocs");
    sandbox.write(
        &format!("{crocs}/body.png"),
        &solid_png(256, 256, [200, 30, 30, 255]),
    );
    sandbox.write(
        &format!("{crocs}/body_mip2.png"),
        &solid_png(256, 256, [30, 30, 200, 255]),
    );
    let entries = compile_entries(&sandbox, export, 21);
    for (path, expected) in [(COMMON_BODY, [30, 200, 30]), (PLAYER_BODY, [30, 30, 200])] {
        let body = decoded(&entries, path);
        assert_level_color(level_color(&body, 2), 2, expected, path);
    }
    assert!(
        entries.keys().all(|path| !path.contains("_mip")),
        "a level file is never written as a texture of its own: {:?}",
        entries.keys().collect::<Vec<_>>()
    );
}

// TC-TEX-26
#[test]
fn a_level_file_is_held_to_no_size_rule() {
    // GIVEN a 256x256 body.png beside a 2x2 body_mip2.png and a 102x60 body_mip3.png: no size
    // finding for either level file, and their levels are theirs, resized; GIVEN the same
    // 102x60 file alone as skin.png it reports its engine's size finding.
    let export = "co Midcup Mip Size";
    let blue = solid_png(102, 60, [30, 30, 200, 255]);
    for (version, path, code) in [
        (21, PLAYER_BODY, "texture_not_pow2"),
        (17, PLAYER_BODY_DDS, "texture_not_div4"),
    ] {
        let sandbox = Sandbox::new(&format!("mip_levels_size_{version}"));
        write_body_player(
            &sandbox,
            export,
            "05",
            &[
                ("body.png", solid_png(256, 256, [200, 30, 30, 255])),
                ("body_mip2.png", solid_png(2, 2, [30, 200, 30, 255])),
                ("body_mip3.png", blue.clone()),
            ],
        );
        write_skin_player(&sandbox, export, "06", "skin.png", &blue);
        let pes = PesVersion::from_number(version.into()).unwrap();
        sandbox.complete_for(&format!("exports/{export}"), pes, &[]);
        let run = sandbox.run(
            &pes_settings(&sandbox, version),
            &["compile", "--no-deploy"],
        );
        let messages = run.messages();
        let sizes: Vec<&str> = findings_of(&messages, export)
            .into_iter()
            .filter(|line| {
                ["texture_not_pow2", "texture_not_div4", "texture_too_small"]
                    .iter()
                    .any(|code| line.contains(code))
            })
            .collect();
        assert_eq!(
            sizes,
            [format!(
                "Error {code} [DropFolder] at Players/06 - A (file=skin.png)"
            )],
            "PES {version}: only the lone texture is held to a size rule"
        );
        let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
        let body = decoded(&entries, path);
        for (level, color) in [(2, [30, 200, 30]), (3, [30, 30, 200])] {
            let label = format!("PES {version}, resized level file");
            assert_level_color(level_color(&body, level), level, color, &label);
        }
    }
}

// TC-TEX-27
#[test]
fn mip_level_findings_and_their_dispositions() {
    let sandbox = Sandbox::new("mip_level_findings");
    let green = solid_png(64, 64, [30, 200, 30, 255]);

    // GIVEN a 256x256 body.png beside body_mip7-9.png: one texture_mip_level_missing, and
    // its levels 7 and 8 come from the file.
    write_body_player(
        &sandbox,
        "co Midcup Mips Missing",
        "05",
        &[
            ("body.png", solid_png(256, 256, [200, 30, 30, 255])),
            ("body_mip7-9.png", green.clone()),
        ],
    );

    // GIVEN body_mip2.png and body_mip1-3.png beside a body.png: texture_mip_overlap.
    write_body_player(
        &sandbox,
        "co Midcup Mips Overlap",
        "05",
        &[
            ("body.png", solid_png(256, 256, [200, 30, 30, 255])),
            ("body_mip2.png", green.clone()),
            ("body_mip1-3.png", green.clone()),
        ],
    );

    // GIVEN touching ranges, body_mip2.png and body_mip3-4.png: no overlap.
    write_body_player(
        &sandbox,
        "co Midcup Mips Touching",
        "05",
        &[
            ("body.png", solid_png(256, 256, [200, 30, 30, 255])),
            ("body_mip2.png", green.clone()),
            ("body_mip3-4.png", green.clone()),
        ],
    );

    // GIVEN body_mip0.png beside a body.png: texture_mip_invalid.
    write_body_player(
        &sandbox,
        "co Midcup Mips Invalid",
        "05",
        &[
            ("body.png", solid_png(256, 256, [200, 30, 30, 255])),
            ("body_mip0.png", green.clone()),
        ],
    );

    // GIVEN a lone body_mip2.png (no body texture): an ordinary texture, no mip finding.
    write_skin_player(
        &sandbox,
        "co Midcup Mips Lone",
        "05",
        "skin.png",
        &solid_png(256, 256, [200, 30, 30, 255]),
    );
    sandbox.write(
        "exports/co Midcup Mips Lone/Players/05 - A/body_mip2.png",
        &green,
    );

    // GIVEN a single-level 256x256 body.dds beside body_mip7-9.png: the smallest level
    // comes from the header's width and height, not the stored level count, so exactly one
    // texture_mip_level_missing, on level 9.
    write_body_player(
        &sandbox,
        "co Midcup Mips Stored",
        "05",
        &[
            ("body.dds", bc1_dds_levels(256, 256, 1)),
            ("body_mip7-9.png", green),
        ],
    );

    let pes = PesVersion::Pes21;
    for export in [
        "co Midcup Mips Missing",
        "co Midcup Mips Overlap",
        "co Midcup Mips Touching",
        "co Midcup Mips Invalid",
        "co Midcup Mips Lone",
        "co Midcup Mips Stored",
    ] {
        sandbox.complete_for(&format!("exports/{export}"), pes, &[]);
    }
    let check = sandbox.run(&pes21_settings(&sandbox), &["check"]);
    let lines = check.messages();

    let missing = findings_of(&lines, "co Midcup Mips Missing");
    assert_eq!(
        missing
            .iter()
            .filter(|line| line.contains("texture_mip"))
            .count(),
        1,
        "{missing:?}"
    );
    assert!(
        missing.iter().any(|line| line.contains(
            "Warning texture_mip_level_missing [Keep] at Players/05 - A (file=body_mip7-9.png, smallest=8)"
        )),
        "{missing:?}"
    );

    let overlap = findings_of(&lines, "co Midcup Mips Overlap");
    assert!(
        overlap.iter().any(|line| line.contains(
            "Error texture_mip_overlap [DropFolder] at Players/05 - A (file=body.png, levels=body_mip1-3.png, body_mip2.png)"
        )),
        "{overlap:?}"
    );

    let touching = findings_of(&lines, "co Midcup Mips Touching");
    assert!(
        touching.iter().all(|line| !line.contains("texture_mip")),
        "touching ranges share no level: {touching:?}"
    );

    let invalid = findings_of(&lines, "co Midcup Mips Invalid");
    assert!(
        invalid.iter().any(|line| line.contains(
            "Error texture_mip_invalid [DropFolder] at Players/05 - A (file=body_mip0.png)"
        )),
        "{invalid:?}"
    );

    let lone = findings_of(&lines, "co Midcup Mips Lone");
    assert!(
        lone.iter().all(|line| !line.contains("texture_mip")),
        "a level file with no texture of its stem is an ordinary texture: {lone:?}"
    );

    let stored = findings_of(&lines, "co Midcup Mips Stored");
    let stored_missing: Vec<&&str> = stored
        .iter()
        .filter(|line| line.contains("texture_mip_level_missing"))
        .collect();
    assert_eq!(
        stored_missing.len(),
        1,
        "the smallest level is the full chain's last, not the stored count's: {stored:?}"
    );
    assert!(
        stored_missing[0].contains("smallest=8"),
        "a single-level 256x256 DDS still has levels 0 to 8: {stored:?}"
    );

    // The first case through compile, in an export of its own (six exports of one team
    // would be duplicates): its levels 7 and 8 are the file's.
    let sandbox = Sandbox::new("mip_level_compile");
    write_body_player(
        &sandbox,
        "co Midcup Mips Missing",
        "05",
        &[
            ("body.png", solid_png(256, 256, [200, 30, 30, 255])),
            ("body_mip7-9.png", solid_png(64, 64, [30, 200, 30, 255])),
        ],
    );
    let pes = PesVersion::Pes21;
    sandbox.complete_for("exports/co Midcup Mips Missing", pes, &[]);
    let compile = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);
    let cpk = sandbox.root.join("output/4cc_99_test.cpk");
    assert!(
        cpk.exists(),
        "no CPK; exit {} messages {:?}",
        compile.exit_code(),
        compile.messages()
    );
    let entries = cpk_entries(&cpk);
    let body = decoded(&entries, PLAYER_BODY);
    for level in [7, 8] {
        let color = level_color(&body, level);
        assert_level_color(color, level, [30, 200, 30], "missing case");
    }
}

// TC-TEX-27
#[test]
fn a_lone_level_file_is_written_under_its_whole_name() {
    let sandbox = Sandbox::new("mip_level_lone");
    let export = "co Midcup Mips Lone";
    write_skin_player(
        &sandbox,
        export,
        "05",
        "skin.png",
        &solid_png(64, 64, [200, 30, 30, 255]),
    );
    sandbox.write(
        &format!("exports/{export}/Players/05 - A/body_mip2.png"),
        &solid_png(64, 64, [30, 200, 30, 255]),
    );

    let entries = compile_entries(&sandbox, export, 21);

    let lone = decoded(&entries, &PLAYER_BODY.replace("body", "body_mip2"));
    assert_level_color(level_color(&lone, 0), 0, [30, 200, 30], "lone");
}

// An invalid level file is no level file anywhere but its finding: under `pass_through`
// it converts and is written as an ordinary texture of its own stem, and the deep pass
// holds it to the ordinary size rule.
// TC-TEX-27
#[test]
fn an_invalid_level_file_is_an_ordinary_texture_under_pass_through() {
    let sandbox = Sandbox::new("mip_levels_invalid_passthrough");
    let export = "co Midcup Mips Invalid Kept";
    write_body_player(
        &sandbox,
        export,
        "05",
        &[
            ("body.png", solid_png(256, 256, [200, 30, 30, 255])),
            ("body_mip0.png", solid_png(64, 64, [30, 200, 30, 255])),
        ],
    );
    sandbox.write(
        &format!("exports/{export}/Common/body.png"),
        &solid_png(256, 256, [200, 30, 30, 255]),
    );
    sandbox.write(
        &format!("exports/{export}/Common/body_mip0.png"),
        &solid_png(64, 64, [30, 200, 30, 255]),
    );
    let pes = PesVersion::Pes21;
    sandbox.complete_for(&format!("exports/{export}"), pes, &[]);
    let run = sandbox.run(
        &pass_through_settings(&sandbox),
        &["compile", "--no-deploy"],
    );
    let cpk = sandbox.root.join("output/4cc_99_test.cpk");
    assert!(
        cpk.exists(),
        "no CPK; exit {} messages {:?}",
        run.exit_code(),
        run.messages()
    );
    let entries = cpk_entries(&cpk);
    assert!(
        entries.contains_key(PLAYER_MIP0),
        "the invalid level file is written as its own texture: {:?}",
        entries.keys().collect::<Vec<_>>()
    );
    assert!(
        entries.contains_key(COMMON_MIP0),
        "the Common invalid level file is written as its own texture: {:?}",
        entries.keys().collect::<Vec<_>>()
    );
    // Neither `body` takes the invalid file's levels: level 2 is the texture's own red.
    for path in [PLAYER_BODY, COMMON_BODY] {
        let body = decoded(&entries, path);
        assert_level_color(level_color(&body, 2), 2, [200, 30, 30], path);
    }
}

// TC-TEX-27
#[test]
fn an_invalid_level_file_is_held_to_the_size_rule() {
    let sandbox = Sandbox::new("mip_levels_invalid_size");
    let export = "co Midcup Mips Invalid Size";
    write_body_player(
        &sandbox,
        export,
        "05",
        &[
            ("body.png", solid_png(256, 256, [200, 30, 30, 255])),
            ("body_mip0.png", solid_png(100, 60, [30, 200, 30, 255])),
        ],
    );
    let pes = PesVersion::Pes21;
    sandbox.complete_for(&format!("exports/{export}"), pes, &[]);
    let check = sandbox.run(&pes21_settings(&sandbox), &["check"]);
    let lines = check.messages();
    let findings = findings_of(&lines, export);
    assert!(
        findings.iter().any(|line| line.contains(
            "Error texture_mip_invalid [DropFolder] at Players/05 - A (file=body_mip0.png)"
        )),
        "{findings:?}"
    );
    assert!(
        findings.iter().any(|line| line.contains(
            "Error texture_not_pow2 [DropFolder] at Players/05 - A (file=body_mip0.png)"
        )),
        "an invalid level file is an ordinary texture for the size rule: {findings:?}"
    );
}

// A texture that carries one level and is not a power of two is held to the chain
// rule once a level file gives it a chain, in a player folder and in `Common/`
// reached by a link; at powers of two it passes.
// TC-TEX-26
#[test]
fn a_level_file_holds_a_one_level_texture_to_the_chain_rule() {
    let sandbox = Sandbox::new("mip_levels_pow2");
    let export = "co Midcup Mip Pow2";
    write_body_player(
        &sandbox,
        export,
        "05",
        &[
            ("body.dds", bc1_dds_levels(300, 300, 1)),
            ("body_mip2.png", solid_png(64, 64, [30, 200, 30, 255])),
        ],
    );
    write_body_player(
        &sandbox,
        export,
        "06",
        &[
            ("body.dds", bc1_dds_levels(256, 256, 1)),
            ("body_mip2.png", solid_png(64, 64, [30, 200, 30, 255])),
        ],
    );
    // The same 300x300 pair in `Common/jessie/`, reached by slot 07's texture link.
    let player = format!("exports/{export}/Players/07 - A");
    sandbox.write(&format!("{player}/jessie/body.dds.common"), b"");
    sandbox.write(
        &format!("{player}/body.png"),
        &solid_png(256, 256, [200, 30, 30, 255]),
    );
    sandbox.write(
        &format!("{player}/fcl_hair.fmdl"),
        &hair_model_naming("body.dds"),
    );
    sandbox.write(
        &format!("exports/{export}/Common/jessie/body.dds"),
        &bc1_dds_levels(300, 300, 1),
    );
    sandbox.write(
        &format!("exports/{export}/Common/jessie/body_mip2.png"),
        &solid_png(64, 64, [30, 200, 30, 255]),
    );
    sandbox.complete_for(&format!("exports/{export}"), PesVersion::Pes21, &[]);
    let check = sandbox.run(&pes21_settings(&sandbox), &["check"]);
    let lines = check.messages();
    let findings = findings_of(&lines, export);
    assert!(
        findings.iter().any(|line| line
            .contains("Error texture_not_pow2 [DropFolder] at Players/05 - A (file=body.dds)")),
        "{findings:?}"
    );
    assert!(
        findings.iter().any(|line| line.contains("texture_not_pow2")
            && line.contains("Common/jessie")
            && line.contains("body.dds")),
        "{findings:?}"
    );
    assert!(
        findings
            .iter()
            .all(|line| !(line.contains("texture_not_pow2") && line.contains("06 - A"))),
        "256x256 is powers of two: {findings:?}"
    );
}

// A level file whose header reads but whose pixel data is cut short fails the
// texture's task under the level file's own name, not the texture's.
// TC-TEX-26
#[test]
fn a_level_file_that_fails_to_decode_is_named_in_the_failure() {
    let sandbox = Sandbox::new("mip_levels_decode");
    let export = "co Midcup Mip Decode";
    let mut cut = bc1_dds_levels(64, 64, 1);
    cut.truncate(cut.len() / 2);
    write_body_player(
        &sandbox,
        export,
        "05",
        &[
            ("body.png", solid_png(256, 256, [200, 30, 30, 255])),
            ("body_mip2.dds", cut),
        ],
    );
    let pes = PesVersion::from_number(21).unwrap();
    sandbox.complete_for(&format!("exports/{export}"), pes, &[]);
    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);
    let lines = run.messages();
    let findings = findings_of(&lines, export);
    assert!(
        findings
            .iter()
            .any(|line| line.contains("folder_pack_failed")
                && line.contains("cannot convert body_mip2.dds")),
        "{findings:?}"
    );
    assert!(
        findings
            .iter()
            .all(|line| !line.contains("cannot convert body.png")),
        "the failure names the level file, not the texture: {findings:?}"
    );
}

/// The `Common/jessie/` texture home on Fox, for a file of its own stem.
const COMMON_JESSIE_BODY: &str =
    "Asset/model/character/common/714/jessie/sourceimages/#windx11/body.ftex";

/// The same home as a Fox model names it.
const COMMON_JESSIE_DIRECTORY: &str =
    "/Assets/pes16/model/character/common/714/jessie/sourceimages/";

/// Writes a player whose only `.common` link is `link` in its `jessie/` subfolder, its own
/// `body.png` beside it so its model resolves, and `Common/jessie/`'s `files`.
fn write_linked_jessie(sandbox: &Sandbox, export: &str, link: &str, files: &[(&str, Vec<u8>)]) {
    let link_name = format!("jessie/{link}");
    write_body_player(
        sandbox,
        export,
        "05",
        &[
            ("body.png", solid_png(256, 256, [200, 30, 30, 255])),
            (link_name.as_str(), Vec::new()),
        ],
    );
    for (name, bytes) in files {
        sandbox.write(&format!("exports/{export}/Common/jessie/{name}"), bytes);
    }
}

// A `.common` link naming a `Common/` texture also reaches the `_mip` files beside it.
// TC-TEX-29
#[test]
fn a_texture_link_brings_the_mip_files_beside_its_target() {
    // GIVEN the player's own body.png and the linked one hold the same bytes, a level file beside
    // the second alone: his own keeps its red level 2.
    let sandbox = Sandbox::new("mip_levels_link");
    let export = "co Midcup Mip Link";
    write_linked_jessie(
        &sandbox,
        export,
        "body.png.common",
        &[
            ("body.png", solid_png(256, 256, [200, 30, 30, 255])),
            // A capitalised stem: a stem compare without case-folding misses it.
            ("Body_MIP2.png", solid_png(256, 256, [30, 200, 30, 255])),
        ],
    );
    sandbox.complete_for(&format!("exports/{export}"), PesVersion::Pes21, &[]);
    // A compile keeps each conversion, to use it again for the same texture. On one thread the
    // second body.png is always converted with the first's result kept, which must not serve it;
    // two threads can convert both at once, with nothing kept yet.
    let settings = format!("{}thread_count = 1\n", pes21_settings(&sandbox));
    let run = sandbox.run(&settings, &["compile", "--no-deploy"]);
    assert_eq!(run.exit_code(), 0);
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    for (path, expected) in [
        (COMMON_JESSIE_BODY, [30, 200, 30]),
        (PLAYER_BODY, [200, 30, 30]),
    ] {
        let body = decoded(&entries, path);
        assert_level_color(level_color(&body, 2), 2, expected, path);
    }
    assert!(
        entries
            .keys()
            .all(|path| !path.to_lowercase().contains("_mip")),
        "a level file is never written as a texture of its own: {:?}",
        entries.keys().collect::<Vec<_>>()
    );
}

// An invalid `_mip` file beside a linked texture reaches the member as its finding.
// TC-TEX-29
#[test]
fn a_texture_link_brings_an_invalid_level_file_for_its_finding() {
    let sandbox = Sandbox::new("mip_levels_link_invalid");
    let export = "co Midcup Mip Link Invalid";
    write_linked_jessie(
        &sandbox,
        export,
        "body.png.common",
        &[
            ("body.png", solid_png(256, 256, [200, 30, 30, 255])),
            ("body_mip0.png", solid_png(64, 64, [30, 200, 30, 255])),
        ],
    );
    sandbox.complete_for(&format!("exports/{export}"), PesVersion::Pes21, &[]);
    let check = sandbox.run(&pes21_settings(&sandbox), &["check"]);
    let lines = check.messages();
    let findings = findings_of(&lines, export);
    assert!(
        findings
            .iter()
            .any(|line| line.contains("texture_mip_invalid") && line.contains("body_mip0")),
        "{findings:?}"
    );
}

// A link brings its target's `_mip` files only: an unrelated `_mip` file of the
// directory, with no texture of its stem, is not read and not packed.
// TC-TEX-29
#[test]
fn a_texture_link_brings_only_the_targets_own_level_files() {
    let sandbox = Sandbox::new("mip_levels_link_unrelated");
    let export = "co Midcup Mip Link Unrelated";
    write_linked_jessie(
        &sandbox,
        export,
        "body.png.common",
        &[
            ("body.png", solid_png(256, 256, [200, 30, 30, 255])),
            ("body_mip2.png", solid_png(256, 256, [30, 200, 30, 255])),
            ("arms_mip2.png", solid_png(256, 256, [30, 30, 200, 255])),
        ],
    );
    let entries = compile_entries(&sandbox, export, 21);
    assert!(
        entries.keys().all(|path| !path.contains("arms")),
        "an unlinked `_mip` file is not packed: {:?}",
        entries.keys().collect::<Vec<_>>()
    );
}

// A link naming an alpha-named `Common/` texture also reaches the `_mip` files of its
// base beside it, and stands for the base in the player's models.
// TC-TEX-29
#[test]
fn a_texture_link_brings_the_mip_files_of_an_alpha_named_target() {
    let sandbox = Sandbox::new("mip_levels_link_alpha");
    let export = "co Midcup Mip Link Alpha";
    write_linked_jessie(
        &sandbox,
        export,
        "body_mips_alpha255-0.png.common",
        &[
            (
                "body_mips_alpha255-0.png",
                solid_png(256, 256, [200, 30, 30, 255]),
            ),
            // A capitalised stem: a stem compare without case-folding misses it.
            ("Body_MIP1.png", solid_png(256, 256, [30, 200, 30, 255])),
        ],
    );
    sandbox.write(
        &format!("exports/{export}/Players/05 - A/fcl_hair.fmdl"),
        &model_naming_in("body.dds", "./jessie/"),
    );
    let entries = compile_entries(&sandbox, export, 21);
    let body = decoded(&entries, COMMON_JESSIE_BODY);
    assert_level_color(level_color(&body, 1), 1, [30, 200, 30], "linked level 1");
    assert_level_alpha(level_color(&body, 1), 1, 255, 0, "linked level 1");
    assert_level_alpha(level_color(&body, 2), 2, 0, 0, "linked level 2");
    assert_eq!(body_directories(&entries), [COMMON_JESSIE_DIRECTORY]);
    assert!(
        entries
            .keys()
            .all(|path| !path.to_lowercase().contains("_mip")),
        "a level file and the alpha name are never written as textures of their own: {:?}",
        entries.keys().collect::<Vec<_>>()
    );
}

/// Asserts mip `level`'s mean alpha is within `tolerance` of `expected`.
fn assert_level_alpha(color: [u32; 4], level: usize, expected: u32, tolerance: u32, label: &str) {
    let got = color[3];
    assert!(
        got.abs_diff(expected) <= tolerance,
        "{label} level {level} alpha: got {got}, want {expected}"
    );
}

// TC-TEX-28
#[test]
fn an_alpha_named_texture_is_its_base_with_faded_levels() {
    // GIVEN an opaque 256x256 body_mips_alpha255-255-127-0.png: the player's `body`
    // texture, BC3, levels 0 and 1 opaque, level 2 at half alpha, levels 3 to 8
    // transparent; no entry's path holds `mips_alpha`.
    let export = "co Midcup Mips Alpha";
    for (version, path) in [(21, PLAYER_BODY), (17, PLAYER_BODY_DDS)] {
        let sandbox = Sandbox::new(&format!("mip_levels_alpha_{version}"));
        write_body_player(
            &sandbox,
            export,
            "05",
            &[(
                "body_mips_alpha255-255-127-0.png",
                solid_png(256, 256, [200, 30, 30, 255]),
            )],
        );
        let pes = PesVersion::from_number(version.into()).unwrap();
        sandbox.complete_for(&format!("exports/{export}"), pes, &[]);
        let run = sandbox.run(
            &pes_settings(&sandbox, version),
            &["compile", "--no-deploy"],
        );
        let lines = run.messages();
        let findings = findings_of(&lines, export);
        assert!(
            findings
                .iter()
                .all(|line| !line.contains("texture_not_found")),
            "PES {version}: the model still names `body`: {findings:?}"
        );
        let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
        let body = decoded(&entries, path);
        assert_eq!(
            body.blocks.as_ref().map(|blocks| blocks.codec),
            Some(BlockCodec::Bc3),
            "PES {version}: the written texture is BC3"
        );
        assert_eq!(body.mips.len(), 9, "PES {version}");
        for level in 0..9 {
            let (expected, tolerance) = match level {
                0 | 1 => (255, 0),
                2 => (127, 1),
                _ => (0, 0),
            };
            let label = format!("PES {version}");
            let color = level_color(&body, level);
            assert_level_alpha(color, level, expected, tolerance, &label);
        }
        assert!(
            entries.keys().all(|path| !path.contains("mips_alpha")),
            "PES {version}: the alpha name is never written as a texture of its own: {:?}",
            entries.keys().collect::<Vec<_>>()
        );
    }
}

// TC-TEX-28
#[test]
fn an_alpha_list_fades_the_two_levels_a_file_keeps_or_the_chain_made_from_its_only_one() {
    // GIVEN a 16x16 body_mips_alpha255-127-0.dds holding one level, or the same as an .ftex: the
    // texture written holds the full chain, each level faded by its value, and nothing is
    // reported. GIVEN it holding two, red and yellow, THEN the texture written holds those two,
    // each in its own color, and the third value, which has no level, is reported.
    let (red, yellow) = ([200, 30, 30, 255], [220, 190, 20, 255]);
    let export = "co Midcup Mips Alpha Stored Levels";
    // The colors of the levels stored, the color and the alpha of each level written, and the
    // smallest level that the list is told of.
    for (stored, written, smallest) in [
        (
            &[red][..],
            &[(red, 255), (red, 127), (red, 0), (red, 0), (red, 0)][..],
            None,
        ),
        (&[red, yellow], &[(red, 255), (yellow, 127)], Some(1)),
    ] {
        let levels = Decoded {
            width: 16,
            height: 16,
            mips: stored
                .iter()
                .zip([16, 8])
                .map(|(color, side)| color.repeat(side * side))
                .collect(),
            blocks: None,
            authored_mips: true,
            uncompressed: false,
        };
        let dds = encode_dds(&levels, BlockCodec::Bc1).unwrap();
        let ftex = ftex::dds_to_ftex(&dds, ftex::ColorSpace::Normal).unwrap();
        for (format, extension, bytes) in [
            (SourceFormat::Dds, "dds", &dds),
            (SourceFormat::Ftex, "ftex", &ftex),
        ] {
            let count = decode(bytes, format).unwrap().mips.len();
            assert_eq!(count, stored.len(), "premise: the {extension}'s levels");
            for (version, path) in [(21, PLAYER_BODY), (17, PLAYER_BODY_DDS)] {
                let label = format!("PES {version}, .{extension} of {count}");
                let sandbox = Sandbox::new(&format!(
                    "mip_levels_alpha_stored_{count}_{version}_{extension}"
                ));
                let name = format!("body_mips_alpha255-127-0.{extension}");
                write_body_player(&sandbox, export, "05", &[(&name, bytes.clone())]);
                let pes = PesVersion::from_number(version.into()).unwrap();
                sandbox.complete_for(&format!("exports/{export}"), pes, &[]);
                let run = sandbox.run(
                    &pes_settings(&sandbox, version),
                    &["compile", "--no-deploy"],
                );
                let lines = run.messages();
                let reported: Vec<&str> = findings_of(&lines, export)
                    .into_iter()
                    .filter(|line| line.contains("texture_mip"))
                    .collect();
                let expected = smallest.map(|smallest| {
                    format!(
                        "Warning texture_mip_level_missing [Keep] at Players/05 - A (file={name}, smallest={smallest})"
                    )
                });
                assert_eq!(reported, Vec::from_iter(expected), "{label}");
                let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
                let body = decoded(&entries, path);
                assert_eq!(body.mips.len(), written.len(), "{label}");
                for (level, &([r, g, b, _], alpha)) in written.iter().enumerate() {
                    let color = level_color(&body, level);
                    assert_level_alpha(color, level, alpha, 1, &label);
                    // Block compression need not keep the color of a level that cannot be seen.
                    if alpha > 0 {
                        assert_level_color(color, level, [r, g, b], &label);
                    }
                }
            }
        }
    }
}

// TC-TEX-28
#[test]
fn a_subfolder_named_as_an_alpha_list_gives_its_textures_none() {
    // GIVEN skin.png in a subfolder named body_mips_alpha255-0/, and body_mips_alpha255-0.png in
    // the subfolder jessie/: no finding names skin.png, which is not faded, and jessie/'s body is.
    let sandbox = Sandbox::new("mip_levels_alpha_subfolder");
    let export = "co Midcup Mips Alpha Subfolder";
    write_body_player(
        &sandbox,
        export,
        "05",
        &[
            ("body.png", solid_png(64, 64, [200, 30, 30, 255])),
            (
                "body_mips_alpha255-0/skin.png",
                solid_png(64, 64, [30, 200, 30, 255]),
            ),
            (
                "jessie/body_mips_alpha255-0.png",
                solid_png(64, 64, [30, 200, 30, 255]),
            ),
        ],
    );
    sandbox.complete_for(&format!("exports/{export}"), PesVersion::Pes21, &[]);
    for command in [&["check"][..], &["compile", "--no-deploy"]] {
        let run = sandbox.run(&pes21_settings(&sandbox), command);
        let lines = run.messages();
        let findings = findings_of(&lines, export);
        assert!(
            findings.iter().all(|line| !line.contains("skin.png")),
            "{command:?}: {findings:?}"
        );
    }
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    for (below, alpha) in [
        ("body_mips_alpha255-0/sourceimages/#windx11/skin.ftex", 255),
        ("jessie/sourceimages/#windx11/body.ftex", 0),
    ] {
        let path = format!("Asset/model/character/common/714/05 - A/{below}");
        let texture = decoded(&entries, &path);
        assert_level_alpha(level_color(&texture, 1), 1, alpha, 0, below);
    }
}

// TC-TEX-28
#[test]
fn a_common_alpha_named_texture_fades_its_levels() {
    // GIVEN Common/body_mips_alpha255-0.png: the Common `body` texture's level 1
    // alpha 0.
    let sandbox = Sandbox::new("mip_levels_alpha_common");
    let export = "co Midcup Mips Alpha Common";
    sandbox.write(
        &format!("exports/{export}/Common/body_mips_alpha255-0.png"),
        &solid_png(256, 256, [200, 30, 30, 255]),
    );
    let entries = compile_entries(&sandbox, export, 21);
    let body = decoded(&entries, COMMON_BODY);
    assert_level_alpha(level_color(&body, 1), 1, 0, 0, "common level 1");
}

// TC-TEX-28
#[test]
fn a_linked_common_model_finds_the_alpha_named_textures_base() {
    // GIVEN a player whose only `.common` link reaches `Common/jessie/hair.fmdl`,
    // which names `body`, and `Common/jessie/body_mips_alpha255-0.png` the only
    // `body` texture: the written model's `body` path is the Common output's, and
    // no missing-texture finding is reported.
    let sandbox = Sandbox::new("mip_levels_alpha_common_model");
    let export = "co Midcup Mips Alpha Common Model";
    let player = format!("exports/{export}/Players/05 - A");
    sandbox.write(&format!("{player}/jessie/hair.fmdl.common"), b"");
    sandbox.write(
        &format!("exports/{export}/Common/jessie/hair.fmdl"),
        &hair_model_naming("body.dds"),
    );
    sandbox.write(
        &format!("exports/{export}/Common/jessie/body_mips_alpha255-0.png"),
        &solid_png(256, 256, [200, 30, 30, 255]),
    );
    let pes = PesVersion::from_number(21).unwrap();
    sandbox.complete_for(&format!("exports/{export}"), pes, &[]);
    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);
    let lines = run.messages();
    let findings = findings_of(&lines, export);
    assert!(
        findings
            .iter()
            .all(|line| !line.contains("texture_not_found")),
        "{findings:?}"
    );
    assert_eq!(run.exit_code(), 0, "{findings:?}");
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    assert!(
        entries.contains_key(COMMON_JESSIE_BODY),
        "{:?}",
        entries.keys().collect::<Vec<_>>()
    );
    assert_eq!(body_directories(&entries), [COMMON_JESSIE_DIRECTORY]);
}

// TC-TEX-28
#[test]
fn an_alpha_fade_multiplies_each_texels_own_alpha() {
    // GIVEN a 256x256 body_mips_alpha255-127.png whose left half is alpha 255 and
    // right half alpha 128: level 1's left half reads about 127 and its right half
    // about 64 — the list's value multiplies the texel's alpha, it does not
    // replace it.
    let sandbox = Sandbox::new("mip_levels_alpha_half");
    let export = "co Midcup Mips Alpha Half";
    let mut rgba = Vec::with_capacity(256 * 256 * 4);
    for _ in 0..256 {
        for x in 0..256u32 {
            rgba.extend_from_slice(&[200, 30, 30, if x < 128 { 255 } else { 128 }]);
        }
    }
    write_body_player(
        &sandbox,
        export,
        "05",
        &[(
            "body_mips_alpha255-127.png",
            encode_png(&rgba, 256, 256).unwrap(),
        )],
    );
    let entries = compile_entries(&sandbox, export, 21);
    let body = decoded(&entries, PLAYER_BODY);
    let level1 = &body.mips[1];
    let (mut left, mut right) = (0u64, 0u64);
    for (index, px) in level1.as_chunks::<4>().0.iter().enumerate() {
        if index % 128 < 64 {
            left += u64::from(px[3]);
        } else {
            right += u64::from(px[3]);
        }
    }
    let half = 64 * 128;
    let mean = |sum: u64| sum as f64 / half as f64;
    assert!(
        (mean(left) - 127.0).abs() <= 2.0,
        "level 1 left half alpha: got {}, want about 127",
        mean(left)
    );
    assert!(
        (mean(right) - 64.0).abs() <= 2.0,
        "level 1 right half alpha: got {}, want about 64",
        mean(right)
    );
}

// TC-TEX-28
#[test]
fn a_level_file_wins_over_the_alpha_fade() {
    // GIVEN body_mip1.png (green, opaque) beside body_mips_alpha255-0.png (red):
    // level 1 green and opaque, level 2 alpha 0.
    let sandbox = Sandbox::new("mip_levels_alpha_levels");
    let export = "co Midcup Mips Alpha Levels";
    write_body_player(
        &sandbox,
        export,
        "05",
        &[
            (
                "body_mips_alpha255-0.png",
                solid_png(256, 256, [200, 30, 30, 255]),
            ),
            ("body_mip1.png", solid_png(256, 256, [30, 200, 30, 255])),
        ],
    );
    let entries = compile_entries(&sandbox, export, 21);
    let body = decoded(&entries, PLAYER_BODY);
    assert_level_color(level_color(&body, 1), 1, [30, 200, 30], "level 1");
    assert_level_alpha(level_color(&body, 1), 1, 255, 0, "level 1");
    assert_level_alpha(level_color(&body, 2), 2, 0, 0, "level 2");
}

// TC-TEX-28
#[test]
fn alpha_name_findings_and_their_dispositions() {
    // GIVEN body_mips_alpha255-300.png and body_nrm_mips_alpha255-0.png each report
    // texture_mip_invalid; a 4x4 body_mips_alpha255-255-255-0-0.png (5 values, smallest
    // 2, two past it) reports texture_mip_level_missing once, with smallest=2; a 4x4
    // body_mips_alpha255-255-0.png (3 values) reports none of the three codes.
    let sandbox = Sandbox::new("mip_levels_alpha_findings");
    let export = "co Midcup Mips Alpha Findings";
    write_body_player(
        &sandbox,
        export,
        "05",
        &[(
            "body_mips_alpha255-300.png",
            solid_png(64, 64, [200, 30, 30, 255]),
        )],
    );
    write_body_player(
        &sandbox,
        export,
        "06",
        &[(
            "body_nrm_mips_alpha255-0.png",
            solid_png(64, 64, [200, 30, 30, 255]),
        )],
    );
    write_body_player(
        &sandbox,
        export,
        "07",
        &[(
            "body_mips_alpha255-255-255-0-0.png",
            solid_png(4, 4, [200, 30, 30, 255]),
        )],
    );
    write_body_player(
        &sandbox,
        export,
        "08",
        &[(
            "body_mips_alpha255-255-0.png",
            solid_png(4, 4, [200, 30, 30, 255]),
        )],
    );
    let pes = PesVersion::from_number(21).unwrap();
    sandbox.complete_for(&format!("exports/{export}"), pes, &[]);
    let check = sandbox.run(&pes21_settings(&sandbox), &["check"]);
    let lines = check.messages();
    let findings = findings_of(&lines, export);
    for slot in ["05 - A", "06 - A"] {
        assert!(
            findings
                .iter()
                .any(|line| line.contains("texture_mip_invalid")
                    && line.contains("mips_alpha")
                    && line.contains(slot)),
            "{slot}: {findings:?}"
        );
    }
    let missing: Vec<&&str> = findings
        .iter()
        .filter(|line| {
            line.contains("texture_mip_level_missing")
                && line.contains("smallest=2")
                && line.contains("07 - A")
        })
        .collect();
    assert_eq!(missing.len(), 1, "one finding per file: {findings:?}");
    let slot08: Vec<&&str> = findings
        .iter()
        .filter(|line| line.contains("08 - A") && line.contains("texture_mip"))
        .collect();
    assert!(
        slot08.is_empty(),
        "no mip finding for three values: {slot08:?}"
    );

    // The same fixture compiled without pass-through: each invalid alpha name
    // drops its folder, as `texture_too_small` does, and the folders without an
    // invalid name are written.
    let compile = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);
    let lines = compile.messages();
    let compiled = findings_of(&lines, export);
    for (slot, file) in [
        ("05 - A", "body_mips_alpha255-300.png"),
        ("06 - A", "body_nrm_mips_alpha255-0.png"),
    ] {
        let line =
            format!("Error texture_mip_invalid [DropFolder] at Players/{slot} (file={file})");
        assert!(
            compiled.contains(&line.as_str()),
            "{line} not in {compiled:?}"
        );
    }
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    for slot in ["05 - A", "06 - A"] {
        assert!(
            entries
                .keys()
                .all(|path| !path.contains(&format!("714/{slot}"))),
            "the invalid name's folder is left out: {slot}"
        );
    }
    for slot in ["07 - A", "08 - A"] {
        assert!(
            entries
                .keys()
                .any(|path| path.contains(&format!("714/{slot}/sourceimages"))),
            "the folder without an invalid name is written: {slot}"
        );
    }
}

// TC-TEX-28
#[test]
fn a_malformed_alpha_name_is_an_ordinary_texture_under_pass_through() {
    // GIVEN body_mips_alpha255-300.png under `pass_through`: written as its own
    // whole stem.
    let sandbox = Sandbox::new("mip_levels_alpha_passthrough");
    let export = "co Midcup Mips Alpha Kept";
    write_body_player(
        &sandbox,
        export,
        "05",
        &[(
            "body_mips_alpha255-300.png",
            solid_png(64, 64, [200, 30, 30, 255]),
        )],
    );
    let pes = PesVersion::Pes21;
    sandbox.complete_for(&format!("exports/{export}"), pes, &[]);
    let run = sandbox.run(
        &pass_through_settings(&sandbox),
        &["compile", "--no-deploy"],
    );
    let cpk = sandbox.root.join("output/4cc_99_test.cpk");
    assert!(
        cpk.exists(),
        "no CPK; exit {} messages {:?}",
        run.exit_code(),
        run.messages()
    );
    let entries = cpk_entries(&cpk);
    assert!(
        entries
            .keys()
            .any(|path| path.contains("body_mips_alpha255-300")),
        "the malformed alpha name is written as its own texture: {:?}",
        entries.keys().collect::<Vec<_>>()
    );
}
