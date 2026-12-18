# Unlimited Tool Works developer recipes. Rules: CONTRIBUTING.md "Testing and verification".
# A recipe is a list of commands, never logic; anything with a branch or a loop is a script
# under scripts/ that the recipe calls.

# Git for Windows' `sh` is not on PATH from a plain PowerShell, so recipes run under PowerShell
# there (the fallback CONTRIBUTING.md names). Recipe lines stay bare commands either way.
# Every line starts at below-normal priority and off the first core, which cargo, rustc and the
# test binaries inherit, so a gate leaves the machine usable; `UTW_PRIORITY=normal` in the
# environment runs it at full speed (scripts/gates/low_priority.py).
set windows-shell := ["python", "scripts/gates/low_priority.py", "powershell.exe", "-NoLogo", "-NoProfile", "-Command"]

python := if os_family() == "windows" { "python" } else { "python3" }
# A script's tests run with a temp folder that is not its own real path, as a CI runner's is
# (scripts/gates/temp_alias.py)
script_test := python + " scripts/gates/temp_alias.py"
# Starts a line that compiles: on Windows it waits for one of the machine's build slots
# (scripts/gates/build_slot.py), elsewhere it is nothing
build := if os_family() == "windows" { python + " scripts/gates/build_slot.py" } else { "" }

# The verification gates, in order. CI runs this same recipe.
gates: line-endings fmt-check acceptance doc-pointers changelog comment-refs colour-literals corner-radius wait-bounds draft-save-layout commit-messages clippy test wasm-check

# Each argument reaches cargo as given, spaces included (`just cargo mutants --re "replace show with"`):
# a recipe line would go through PowerShell, which splits them again, so on Windows the
# arguments go straight to low_priority.py, with no shell between.
#
# Any cargo command at the recipes' lowered priority, for what no recipe covers (`just cargo test -p save_editor pictures`, `just cargo build --release -p studio`)
[windows]
[positional-arguments]
[script("python")]
cargo +args:
    import subprocess, sys
    sys.exit(subprocess.run([sys.executable, "scripts/gates/low_priority.py", sys.executable, "scripts/gates/build_slot.py", "cargo", *sys.argv[1:]]).returncode)

# The same on Linux and macOS, where `sh` keeps each argument whole in "$@"
[unix]
[positional-arguments]
cargo +args:
    cargo "$@"

# Stops a tree's cargo builds and tests and the scripts driving them; an agent's session there keeps running (`just stop`, `just stop sk_gloves14`, `--list` to preview)
stop tree="." *flags:
    {{python}} scripts/builds/stop_builds.py {{tree}} {{flags}}

# Moves each file's inline test module to a `tests.rs` of its own, as a pure move (`just move-tests-out crates/x/src/y.rs`, `--dry-run` to preview)
move-tests-out +files:
    {{python}} scripts/code/move_tests_out.py {{files}}

# The lead's checks of a sidekick's slice in its worktree: the packages' tests, clippy and fmt, then the gates that read text (`just verify-slice ../4cc-studio-temp/sk_x team_compiler`)
verify-slice worktree +packages:
    {{build}} {{python}} scripts/review/verify_slice.py {{quote(worktree)}} {{packages}}

# Gate 1: formatting
fmt-check:
    cargo fmt --all --check

# Gate 2: lints, warnings denied
clippy:
    {{build}} cargo clippy --workspace --all-targets -- -D warnings

# Gate 3: tests, the workspace's test binaries four at once (scripts/gates/run_tests.py says why)
test:
    {{script_test}} scripts/gates/run_tests_test.py
    {{script_test}} scripts/gates/process_tree_test.py
    {{script_test}} scripts/gates/low_priority_test.py
    {{script_test}} scripts/gates/build_slot_test.py
    {{script_test}} scripts/gates/wsl_tests_test.py
    {{script_test}} scripts/gates/wsl_gates_test.py
    {{script_test}} scripts/review/verify_slice_test.py
    {{script_test}} scripts/code/move_tests_out_test.py
    {{script_test}} scripts/drafts/bundle_drafts_test.py
    {{script_test}} scripts/drafts/draft_compare_test.py
    {{script_test}} scripts/census/census_test.py
    {{script_test}} scripts/census/kit_config_lists_test.py
    {{script_test}} scripts/library_parity/checkpoint_test.py
    {{script_test}} scripts/library_parity/variants_test.py
    {{script_test}} scripts/library_parity/studio_variants_test.py
    {{script_test}} scripts/release/release_test.py
    {{script_test}} scripts/pages/roadmap_test.py
    {{script_test}} scripts/builds/stale_deps_test.py
    {{script_test}} scripts/builds/clear_caches_test.py
    {{script_test}} scripts/builds/clear_targets_test.py
    {{script_test}} scripts/ingame/saves_test.py
    {{script_test}} scripts/ingame/install_test.py
    {{script_test}} scripts/ingame/game_test.py
    {{script_test}} scripts/gates/doc_readers_test.py
    {{build}} {{python}} scripts/gates/run_tests.py

# The gates with gate 3 over the packages the working tree changes since `base` and the packages depending on them (CONTRIBUTING.md "Testing and verification")
gates-changed base="HEAD": line-endings fmt-check acceptance doc-pointers changelog comment-refs colour-literals corner-radius wait-bounds draft-save-layout (commit-messages base) clippy (test-changed base) wasm-check

# Every commit since `base` has a message of the project's shape (CONTRIBUTING.md "Commits")
commit-messages base="HEAD":
    {{script_test}} scripts/gates/commit_message_test.py
    {{python}} scripts/gates/commit_message.py --range {{base}}

# Gate 3 over the packages the working tree changes since `base` and the packages depending on them
test-changed base="HEAD":
    {{script_test}} scripts/gates/run_tests_test.py
    {{script_test}} scripts/gates/process_tree_test.py
    {{script_test}} scripts/gates/low_priority_test.py
    {{script_test}} scripts/gates/build_slot_test.py
    {{script_test}} scripts/gates/wsl_tests_test.py
    {{script_test}} scripts/gates/wsl_gates_test.py
    {{script_test}} scripts/review/verify_slice_test.py
    {{script_test}} scripts/code/move_tests_out_test.py
    {{script_test}} scripts/drafts/bundle_drafts_test.py
    {{script_test}} scripts/drafts/draft_compare_test.py
    {{script_test}} scripts/census/census_test.py
    {{script_test}} scripts/census/kit_config_lists_test.py
    {{script_test}} scripts/library_parity/checkpoint_test.py
    {{script_test}} scripts/library_parity/variants_test.py
    {{script_test}} scripts/library_parity/studio_variants_test.py
    {{script_test}} scripts/release/release_test.py
    {{script_test}} scripts/pages/roadmap_test.py
    {{script_test}} scripts/builds/stale_deps_test.py
    {{script_test}} scripts/builds/clear_caches_test.py
    {{script_test}} scripts/builds/clear_targets_test.py
    {{script_test}} scripts/ingame/saves_test.py
    {{script_test}} scripts/ingame/install_test.py
    {{script_test}} scripts/ingame/game_test.py
    {{script_test}} scripts/gates/doc_readers_test.py
    {{build}} {{python}} scripts/gates/run_tests.py --changed {{base}}

# The GPU BC7 encoder's tests, ignored by `test` because they need a Vulkan or Metal device and
# no CI runner has one: run by hand before landing a change to `dds_convert`'s `gpu` module.
gpu-tests:
    {{build}} cargo test -p dds_convert --lib -- --ignored gpu::

# The compiled test runner to the user-level cargo bin folder, which `test_runner.cmd` then
# prefers over the Python runner (installed per user, not into the repo, so cargo-mutants'
# copy of the tree finds it too)
install-test-runner:
    {{build}} cargo install --path crates/dev/test_runner --locked --bin utw-test-runner

# Gate 4: studio_core and every lib crate check for wasm32 (list derived from the workspace)
wasm-check:
    {{build}} {{python}} scripts/gates/wasm_check.py

# Gate 5: the acceptance-ID scanner's own tests, then the scan (`report` fails on untrustworthy citations and uncited CLI tests; `strict`, at converge, also on unproven scenarios)
acceptance mode="report":
    {{script_test}} scripts/gates/acceptance_test.py
    {{script_test}} scripts/gates/citation_audit_test.py
    {{python}} scripts/gates/acceptance.py {{mode}}

# Does each test prove the scenario it cites? SubQ Snap asks every citation (converge; needs the network and STUDIO_SNAP_KEY_FILE); report in snap.out/citations.md
citation-audit:
    {{script_test}} scripts/gates/citation_audit_test.py
    {{python}} scripts/gates/citation_audit.py

# Gate 6: the section-pointer check's own tests, then the check (every `file.md` "Section" pointer resolves)
doc-pointers:
    {{script_test}} scripts/gates/doc_pointers_test.py
    {{script_test}} scripts/release/symbolize_log_test.py
    {{python}} scripts/gates/doc_pointers.py

# The changelog check's own tests, then the check ([Unreleased] holds no entry for a tool no release has presented: CONTRIBUTING.md "Commits")
changelog:
    {{script_test}} scripts/gates/changelog_tools_test.py
    {{python}} scripts/gates/changelog_tools.py

# Gate 7: the comment check's own tests, then the check (no code comment or Python docstring
# line cites the project's history, instead of standing on its own: CONTRIBUTING.md "Code
# style")
comment-refs:
    {{script_test}} scripts/gates/comment_refs_test.py
    {{python}} scripts/gates/comment_refs.py

# Gate 8: the colour check's own tests, then the check (no colour is written from literal values
# outside `studio_core`'s theme.rs, whose palette gives each colour its dark and its light value)
colour-literals:
    {{script_test}} scripts/gates/colour_literals_test.py
    {{python}} scripts/gates/colour_literals.py

# Gate 8b: the corner-radius check's own tests, then the check (no corner radius is written as a
# number outside `studio_core`'s theme.rs, which gives every rectangle the suite's 2 points: ST-CORNER-01)
corner-radius:
    {{script_test}} scripts/gates/corner_radius_test.py
    {{python}} scripts/gates/corner_radius.py

# Gate 8c: the wait-bound check's own tests, then the check (no script test bounds a wait on another
# thread or process by other than 120 seconds, or asserts how long a step took: CONTRIBUTING.md "Testing and verification")
wait-bounds:
    {{script_test}} scripts/gates/wait_bounds_test.py
    {{python}} scripts/gates/wait_bounds.py

# Gate 8d: the drafts' save-layout check's own tests, then the check (each version's game folder,
# account level and file name in docs/prototypes/save_layout.js match pes_savefile::save_layout's,
# and no other draft spells a save path itself)
draft-save-layout:
    {{script_test}} scripts/gates/draft_save_layout_test.py
    {{python}} scripts/gates/draft_save_layout.py

# Gate 0, first since it takes a second: the line-endings check's own tests, then the check (every
# tracked file's working copy has the line endings .gitattributes asks: CONTRIBUTING.md "Toolchain notes")
line-endings:
    {{script_test}} scripts/gates/line_endings_test.py
    {{python}} scripts/gates/line_endings.py

# The python_bindings wheel: maturin build, then the smoke test with the wheel on sys.path
# (`just bindings <interpreter>` runs the smoke test under that Python, e.g. Blender's)
bindings interpreter=python:
    {{build}} {{python}} scripts/gates/bindings_check.py --python {{quote(interpreter)}}

# The two Red-parity tests alone (the Fox, pre-Fox and referee tracer exports against Red's CPKs)
parity:
    {{build}} cargo test -p team_compiler --test parity --test parity_prefox

# docs/web/crate_map.html, the crates' dependency map, redrawn from the manifests (after a crate is added)
crate-map:
    {{python}} scripts/pages/crate_map.py

# docs/maintainer/roadmap.html, the maintainer's roadmap, made again from the worklog and git's merges
roadmap:
    {{python}} scripts/pages/roadmap.py

# docs/prototypes/help.js, the drafts' copy of the build's help, written again from the
# build (a test in `studio` fails while it differs)
[script("python")]
draft-help:
    import os, subprocess, sys
    env = {**os.environ, "UTW_WRITE_DRAFT_HELP": "1"}
    sys.exit(subprocess.run(["just", "cargo", "test", "-p", "studio", "--bin", "utw", "draft_help"], env=env).returncode)

# The census index of the real exports' textures and FMDL texture references, brought up to date
# (.census/index.sqlite; queries: scripts/census/README.md)
census-index *args:
    {{python}} scripts/census/index.py {{args}}

# The old exports' variant census and the six real-input checks the Export upgrader's rulings cite
upgrader-variants *args:
    {{python}} scripts/library_parity/variants.py {{args}}

# The upgraded exports' Compiler-branch census: every listed export upgraded, each exit-0
# output counted by studio_variants.py into studio_variants_<tag>.txt
compiler-variants exe tag:
    {{python}} scripts/library_parity/census.py {{quote(exe)}} {{quote(tag)}} --studio-variants

# The kit configs' census: every kit config on the machine through kit_config's own decode,
# tallied by the variants real files carry (.census/kit_configs/; scripts/census/README.md)
kit-config-census:
    {{python}} scripts/census/kit_config_lists.py .census/kit_configs
    {{build}} cargo run --release -p kit_config --example census -- .census/kit_configs/outcomes.tsv .census/kit_configs/loose.txt .census/kit_configs/referee.txt .census/kit_configs/containers.txt --classes .census/kit_config_classes.tsv
    {{python}} scripts/census/summarize.py .census/kit_configs/outcomes.tsv

# Guardrail 4 (fmdl/pes_model dependency denylist), the license allowlist (deny.toml) and the
# crates allowed to compile C (scripts/gates/c_crates.py)
deps-check:
    {{python}} scripts/gates/deps_check.py
    cargo deny check licenses
    {{script_test}} scripts/gates/c_crates_test.py
    {{python}} scripts/gates/c_crates.py

# The portable release bundle of the platform it runs on, target/dist/unlimited-tool-works-<version>-
# windows.7z or -linux.tar.gz, its .sha256 and the kept symbols' archive beside it
release version:
    {{script_test}} scripts/release/release_test.py
    {{build}} {{python}} scripts/release/release.py {{version}}

# On Windows, `just gates` on a commit (default HEAD) on Linux, in WSL's Ubuntu 22.04 in a clone
# on WSL's disk, uncommitted edits left out; first setup: scripts/release/wsl/setup.sh
gates-wsl *commit:
    {{build}} {{python}} scripts/gates/wsl_gates.py {{commit}}

# On Windows, script tests on Linux as CI runs them, in WSL's Ubuntu 22.04 on this tree's files:
# the tests named, or every script test `test` runs; in a worktree, its `.git` link is first
# made one WSL's git follows (relative, or its WSL path until the run ends when its git folder
# is on another drive); first setup: scripts/release/wsl/setup.sh
test-wsl *tests:
    {{python}} scripts/gates/wsl_tests.py {{tests}}

# On Windows, the committed HEAD's Linux bundle packed in WSL's Ubuntu 22.04 (glibc 2.35, the
# release workflow's floor), into the same target/dist; first setup: scripts/release/wsl/setup.sh
release-wsl version:
    {{script_test}} scripts/release/wsl_release_test.py
    {{build}} {{python}} scripts/release/wsl_release.py {{version}}
