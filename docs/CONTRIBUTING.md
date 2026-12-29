# Unlimited Tool Works - Coding rules

Read this in full before writing or changing code. `AGENTS.md` covers orientation, the working
documents, and conduct; this file covers how the code is structured, written, and verified. Every
rule here is enforced in review.

## Architecture rules

Workspace guardrails (details: `spec/core/architecture.md` "Workspace guardrails"). When you
decide to add, split or move a crate, read the decision against them first. If it breaks a guardrail,
amend the guardrail in the same commit, here, in the spec and wherever else a search for the
rule's words finds it stated:

1. Tool crates never depend on tool crates. Shared logic moves down into a lib crate.
2. Every shared dependency is declared once in the root `Cargo.toml` `[workspace.dependencies]`;
   crates inherit with `dep.workspace = true`. egui must be in lock-step workspace-wide.
3. Don't over-split. Lib crates earn their existence through multiple consumers, by being a
   conceptually standalone format, or as code that test builds must compile optimized while its
   one consumer stays unoptimized (`epaint_raster`). No other per-tool companion libs; the
   Compiler stays one crate.
4. `fmdl` and `pes_model` stay PyO3-buildable: no dependency on `studio_core`, `studio`, any tool
   crate, `model_convert`, `egui`, `eframe`, `wgpu`, `tokio`, `smol`, `async-std`, `pyo3`.
5. `cargo clippy` is clean with `-D warnings` from the first commit. Lints are declared once in
   `[workspace.lints.clippy]` (defaults plus `let_underscore_must_use = "deny"`); per-crate
   `#[allow]`s are exceptions to call out, not a default. Prefer `#[expect(lint, reason = "…")]`
   over `#[allow]`: it errors when the lint no longer fires, so suppressions cannot go stale.
6. Every lib crate and `studio_core` must pass `cargo check --target wasm32-unknown-unknown`.
   Native-only parts go behind `#[cfg(not(target_arch = "wasm32"))]` or a cargo feature.

Placement:

- Every tool crate has the same skeleton: `lib.rs` (the `StudioTool` impl, wiring only),
  `settings.rs`, `cli.rs`, `messages.rs`, `view/` (egui, render-only: reads state, emits intents),
  and a `help/` folder of numbered Markdown topics beside `src/`: the tool's chapter of the help
  window, written for members (what to put where, what a message means), never about the code.
  Changes to behavior that users can observe land with their topic in the same diff. Logic goes in modules
  next to these.
- `fmdl` and `pes_model` are split into `format/` (pure `binrw`, byte-identical round-trip),
  `ops/` (format-native algorithms on the crate's own types) and `check.rs` (findings).
- The two tempting misplacements into `studio_core`: format knowledge (→ `aesthetics_export`) and a
  widget used by one tool (→ that tool's `view/`). `studio_core`'s module tree is closed.
- `docs/web/` holds the pages meant to be read in a browser. GitHub Pages publishes `docs/` from
  `main` (`docs/.nojekyll` serves every file as it is), so a page there is at
  `https://the4chancup.github.io/unlimited-tool-works/web/<page>.html`, and the drafts under
  `docs/prototypes/` at `…/prototypes/`. Shipped builds link to some drafts' addresses (the
  Ruleset editor's unbuilt sections: `#ruleset_editor/<section>?demo=1&start=0`). Keep them in
  mind before renaming the `prototypes/` folder, a linked tool's id or section ids, or the `demo`
  and `start` keys, but drafting freely comes first: a link to a section the drafts no longer
  have opens the tool at its first section.
  `docs/web/crate_map.html` draws every crate and the
  workspace crates each one uses, in layers from the binary down to the libs, each lib as high
  as it can go (hover a crate to see its arrows). The commit wrapper ("Commits") redraws it into every commit
  that changes a `Cargo.toml` or the map's script (a merge only when its conflicts are
  generated pages alone, the map among them); `just crate-map` redraws it by hand. The map shows each crate's Cargo.toml `description` on one line above the chart, and
  the script refuses one too long for it, naming the manifest.
- Directory name = package name, with underscores (`pes_savefile`). Hyphens only in CLI subcommands
  and tool ids (`compiler`).
- No `utils.rs`, `helpers.rs`, or `misc.rs`. Helpers belong to the module that uses them; those used
  by several modules belong to the lib that owns the concept. Modules are files, not folders, until
  they pass roughly a thousand lines; then they become a folder with a `mod.rs` of the same name. Test
  modules too: when a `tests.rs` passes that, it keeps the shared helpers and gains a `tests/` folder
  with one file per concern (`save_editor`'s `view/tests.rs` and `view/tests/`). Split it as a pure move
  before anything in it changes, so the review sees the move apart from the edits. The inline tests of
  long files move to a `tests.rs` of their own the same way: `just move-tests-out <file>`, then `just
  cargo fmt --all`.

## Code style

**Intent.** This is boring Rust, for two reasons. First, the code is written largely by agents and
reviewed by a maintainer who is learning Rust as the project goes: code the reviewer cannot follow
is code nobody has verified. Second, most of the rules below close off the paths an agent takes
when fighting the compiler rather than the problem: a trait with one implementor, `Box<dyn Trait>`
for a closed set, an `Rc<RefCell<_>>` graph, a `macro_rules!` for repetitive impls, an `unwrap()`
to make an error go away. Nothing in this domain (binary formats, file I/O, a `rayon` pipeline, an
egui shell) needs anything cleverer than what these rules allow. So: idiomatic at the statement
level (clippy enforces that), boring at the type and architecture level. If a reader has to
understand a trait hierarchy, a lifetime dance or a macro to follow the data, the code is too
clever for this project.

**Rules: defaults that yield to measured performance.** Where a simplification would noticeably
slow the program, keep the fast version and leave a one-line comment saying why it is shaped that
way. Performance-motivated complexity cites a measurement or the plan section that mandates it;
speculative optimization is just as unwelcome as speculative abstraction. Where no measurement can
exist yet (every Phase 2 crate), the plan's data-shape rules stand in for one.

- Plain structs, enums and free functions. Traits need at least two real implementors (test
  doubles and backends the plan names count); `enum` + `match` over `Box<dyn Trait>` so the
  compiler catches the missing case; no `Box<dyn Any>`.
- Newtypes for validated identities at crate boundaries (`TeamName`, `TeamId`, `PlayerSlot`,
  `BootsId`, `CpkStem`, …). Once a raw `String` or `u16` has been validated, it should not leave the
  function that validated it.
- Closed sets are enums. If you are comparing a string against literals, or matching it with a
  `_ =>` arm, make it an `enum`: `serde(rename_all)` for the file format, `Display`/`FromStr` for the
  CLI. `_ =>` arms on our own enums are a smell, because there the compiler stops catching the
  missing case. The same holds for `pes_version::Engine`, which may grow a third engine (PES 12):
  it is branched on with an exhaustive `match`, never tested against one variant with `==`/`!=`
  (comparing two engines is fine), and never derived from an ordering of `PesVersion`
  (`>= Pes18`), so a new engine is a compile error at every site that must decide, not a silent
  misroute.
- Borrow parameters (`&str`, `&Path`, `&[u8]`); own what you store and return (`String`,
  `PathBuf`, `Vec<T>`). Generics over std traits (`impl Read + Seek`, `impl Write`,
  `impl Iterator<Item = T>`) are fine; generics over our own traits, and struct lifetimes, only
  where the plan asks. Bulk data (file bytes, textures, decoded images, mesh buffers) is never
  cloned across an API: `Arc<[u8]>`/`Arc<T>` as the plan specifies, or borrowed. Small values
  clone freely. Files are decoded once on their way through a tool. Each step that reads one gets
  the decoded form (a parsed FMDL, a decompressed texture), never the bytes to decode again,
  and checks of whether any work is needed decode only what they read.
- `pub(crate)` by default. `pub` items are crate API: something another crate, the CLI or the
  Python bindings are meant to call. Tool crates expose almost nothing beyond the `StudioTool` impl.
- Derive macros (`binrw`, `serde`, `thiserror`, `clap`) are the point; use them. No `macro_rules!`
  for anything a function can do.
- Iterator chains are fine as long as they read as one sentence; when one stops doing so, name the
  intermediates. This is a readability guideline, not a `for`-loop rule: never rewrite a `rayon` `par_iter`
  chain into a sequential loop.
- Functions are at most 200 lines of code, a limit clippy keeps (`too_many_lines`). Those that were
  already longer when the limit came carry an `#[expect]` saying so. When you next change one of them,
  split it, or give the `#[expect]` the reason it cannot be split (a match with one arm per kind, a
  table of test cases).
- Early returns over nesting. Small functions with one job. Full-word names; the only abbreviations
  are domain terms (`cpk`, `fmdl`, `fpk`, `ftex`, `mtl`), conventional math/loop names (`i`, `n`,
  `x`/`y`/`z`, `u`/`v`) and the ones std itself uses (`len`, `buf`, `iter`, `ptr`).
- The third copy is a function. Before writing a function, read the one above it; two functions
  that differ in a name and a branch are one function with a parameter. Copy-paste is how a
  module doubles in size without gaining a concept.
- Modules are nouns, not layers. If saying what a module is *about* needs an "and", it is two
  modules. If a `commands.rs`, `handlers.rs` or `state.rs` grows by accretion, it is `utils.rs` with
  a better name.
- Shared mutable state: one lock per concept, never per field, and a fact lives in one place.
  Prefer an immutable `Arc<Snapshot>` swapped whole over a `Mutex<T>` mutated in place; never
  mirror fields of one struct into separate locks so another thread can read them. Ask before using
  a `Mutex<()>` as a semaphore.
- Errors: `thiserror` enums in lib crates, `anyhow` in tools and the binary, `?` everywhere.
  `unwrap`/`expect` only in tests, or on a true invariant with a message that says why it holds.
  What a file holds is never one. Saves, exports, settings files and game files can carry
  any value a game, another tool or a hand wrote: a field wider than ours, a record missing, a
  number out of range. Such values reach the member as an error, a finding or a line in the
  view, never as a panic; `expect`s rest only on what our own code made (a value it built,
  or checked a few lines up). The width of a field in the schema is not such a check: decoded
  values keep the type they were decoded into, because another version may store the field
  wider (PES 2014's gloves ID is 18 bits where the others hold 14). `.lock().unwrap()` on a `std::sync::Mutex` is the one bare `unwrap` allowed: it asserts "no
  thread panicked while holding this lock", which needs no message.
- Discarding a `Result` is a decision, and `clippy::let_underscore_must_use` (denied workspace-wide)
  makes `let _ = fallible()` a compile error. The ways out, in order of preference: handle it
  (`if let Err(e) = … { log::debug!(…) }` is the usual answer for a failure nobody needs to act on);
  route it through one place (a `send` to a receiver that may be gone belongs in one `emit` method
  that documents the disconnected case once, not in `let _` at every call site); or
  `#[expect(clippy::let_underscore_must_use, reason = "…")]` on the statement for the truly
  ignorable; `expect`, not `allow`, so a suppression that stops firing is itself an error.
  Discarding through `.ok();` is the same thing without the reason and is forbidden.
- **Notices and messages that report a result name the thing first, then what was done
  to it**, with no subject: `f.toml written`, `X's stats copied.`, not `Wrote f.toml` or
  `Copied X's stats`. They leave out "successfully" where their colour or severity already says it.
  The rule and its reasons are in `plans/core/gui.md` "Status bar".
- Diagnostics go through `log` (`debug!`/`trace!` in libs, `info!` for stage milestones in tools);
  user-facing findings go through `Message`. Never `println!`/`eprintln!` outside `studio`'s CLI
  result output and `main`. Libs never `error!`: return the error, let the caller decide. No
  `[module]` prefixes; the target carries the module path. Full rules: `spec/core/architecture.md`
  "Diagnostic logging".
- `unsafe` only where an OS API forces it (`match_feed`'s memory source, `elevation`,
  `studio_core`'s running-PES poll, its title bar without an icon and its taskbar relaunch values, `pipeline`'s available-memory read on Windows, the Windows test runner's Job Object
  calls, `crates/dev/test_runner`) and in `python_bindings`, each block preceded by a `// SAFETY:`
  comment. Anywhere else, ask first. Review checks for the comment specifically: agents do not
  write it unprompted.
- `///` doc comment on every `pub` item, written for the PES-literate non-Rustacean: what it is in
  format or pipeline terms, and any invariant the signature does not show. Docs that restate the
  name (`/// Returns the name.`) are worse than none. Link the conditions that another item owns, and
  don't retell them (``when the preview has nothing to do ([`Preview::up_to_date`])``): retellings drop a
  qualifier, and stay wrong when the owner changes. Inline `//` comments only for non-obvious
  *why* (format quirks, perf rationale, SAFETY), never to narrate what the next line does.
- **Code does not refer to the legacy tools or to the project's history.** No tool the suite
  replaces or mirrors (Red, Blue, 4ccEditor, pes-file-tools, the Blender add-ons, the converters,
  texconv) by name or by allusion ("the reference", "the add-on", "the 4cc compilers", "as the
  scripts did", "has always produced"), and no Python function names, in doc comments, comments
  or identifiers: the code describes the format or the behavior as it is ("the layout PES
  accepts", "one frame per mip"), and the plans hold why and which tool showed it. Naming the
  game, Konami's own files or a format's specification owner (DirectX for DDS, CRI for CPK) is
  describing the format, not history. Exceptions: a parity test, whose purpose is comparing with
  a legacy tool's output, may name that tool; a literal an existing file carries (a `Tvers`
  string a parity test must reproduce); and the provenance line of a committed fixture in its
  `README.md`.
- **A comment stands on its own.** Comments are plain sentences a maintainer understands on one
  reading without opening another file: what the item is, or why the code is shaped this way.
  They never cite a plan (`plans/…`, "the core plan", "Phase 8"), `DECISIONS.md` or a decision's
  date, the worklog or the log, a step (`0.0.1m2`, `5.6e`), a review round or concern (`S4a-2`,
  "round A1") or an agent (the sidekick, the reviewer): plans change and move, steps and rounds
  are history, and a chain of pointers in parentheses is what makes a comment unreadable. Write
  short sentences, one idea each, and name things the way the code and the UI do. When the why
  takes more than a few lines, the comment gives the short version and points at the one
  `docs/spec/` section that holds the rest, by file and heading (`spec/core/gui.md` "Scaling
  with the width"), never at a plan; tooling files (`Cargo.toml`, `.cargo/`, the justfile,
  `scripts/`) may point at this file or `RUNBOOK.md`, which specify the tooling, and tests at
  their fixture folder's `README.md`. The code of a view may name the element of its draft it
  reproduces (`the draft's .lrow`): the draft is the view's specification. The acceptance-ID
  lines of tests are not comments in this sense (below, "Testing"). `just comment-refs`
  lists every comment that breaks the pointer half of this rule in one of the forms its
  patterns read, every line of a Python docstring that cites a step, a review round or
  concern, the commit a mutation run was made at, or who decided, and every comment under
  `crates/` that holds one of the legacy tools' names on its list (the tools, their files,
  tables and functions). It reads one line at a time, whole-line comments only: citations
  phrased in other words, wrapped over two lines or placed after code are a review's to find,
  not the gate's. Docstrings may name the documents and agents their script works on,
  since they are its subject.
- No child→parent back-references, anywhere: pass resolved identity/context down as parameters; no
  `Rc<RefCell<_>>` graphs. `Arc` for sharing immutable leaf data across threads (textures,
  snapshots, wake callbacks) is not a parent reference and is what the plan intends.
- **What a view found is tied to the settings it was found with.** A check's rows and a
  dialog's preview describe the install and settings they ran with, so when those change (the
  sidebar's PES version, the switch to a game that started running), the check runs again and
  an open dialog closes. Confirmations act on what their preview showed, the folder included,
  never on a folder resolved again from the settings in the click's frame.
- **Windows fit the screen, and what covers a widget takes its pointer.** Windows whose
  content grows with its input (a cell's findings) scroll inside the screen, their buttons
  always in view. Panels painted over scrolled widgets (a sticky title row) also take the
  pointer there, or the hidden widgets react through them.
- **Two scroll areas under one parent each get an `id_salt`.** egui gives a scroll area an id
  from its parent's, and two `Frame`s in one parent give their contents the same one, so
  unsalted areas inside them share one scroll offset, and the shorter list keeps the longer
  one scrolled to the top.
- **Buttons whose action changes with a state take an id per action.** egui resolves a
  click at the release, by the id that was pressed. The Compiler's main button reads Cancel
  during a compile and Compile after it: with one id, pressing Cancel and releasing after the
  compile has ended on its own starts another. So add such buttons inside
  `ui.push_id(<the state>, …)`, as that one and the Export upgrader's Upgrade button are.
- **Labels inside `ui.horizontal` do not wrap.** egui lays out a horizontal row's text on
  one line, so labels moved into one (to put a space before them) stop wrapping and widen a
  resizable window past its width. Lines that can outgrow their window wrap explicitly
  (`Label::wrap`), or are cut where the row must stay one line (`Label::truncate`): paths,
  file names, team names.
- **When you set a state after the widgets that show it, ask for the next frame.** egui draws again
  only on input or on request, so when a frame changes what it already drew (the log collapsed
  once the grid is measured), it calls `request_repaint`, or the window keeps the old picture
  until the pointer moves. Changes made in answer to that frame's input (a click, a drop)
  need no call: egui draws the next frame after any input. When another part of the shell may
  change a setting after a tool's `tick` (a switch to the running game), the tool compares the
  setting again where it draws.
- **Frames that a delay woke ask for the next one when they take new content.** egui fits a
  scroll position to the content only after drawing it, so lists and logs that became shorter
  can first be drawn past their end, blank. `request_repaint`, or `request_repaint_after` with zero,
  gives two frames, which hides this. Longer delays, as in a poll for a thread's end, give one.
- **Rows of a `show_rows` list that keep state across frames take their id from what they
  show.** `show_rows` skips the automatic ids ahead by the number of rows above the view.
  That keeps a row's automatic id only while every row takes exactly one, so a second widget
  with an automatic id in a row would hand a pressed or dragged row's state to its neighbour
  on the next scroll. The id of a player row
  is its team and slot, given through `ui.interact`, never the one `allocate_rect` makes up.
- **Nothing a frame draws touches a file or the system.** Frames run on every input event,
  each mouse move included, so file reads, folder scans and rebuilds in a draw path run
  that often, and a network path or an unplugged drive turns each into seconds. Do such work
  once per look (when the window opens, when its input changes) and keep its result.
- **Place every new layer or key handler against all the others.** When you add an `Area`, a
  floating window or code that consumes a key, check it against the workspace's other layers, found
  by a search for `Order::` and for the floating windows, never listed from memory: what it
  sits over and under, and who takes the key first. Four things egui does decide the answer:
  - it raises a pressed `Area` above the others of its `Order`, so what a click or a drag
    does to the order is part of the design;
  - a menu drawn earlier in the frame has already closed on the Esc a later handler sees, so
    a guard on "no popup open" reads that state as it was when the frame began;
  - a focused text box in any window takes Esc before a window's own Esc, and loses its
    focus as that frame begins, so such a guard reads the last frame's focus;
  - a window already open that another action points elsewhere (Help opened from a second
    link) is raised again, or it stays behind what the click just raised.

  Tests of such an order assert each layer's `Order` itself, not only its rank against one
  other layer.
- **Text a member reads is written for a layman**: the help chapters, the catalog rows' When and
  Effect, UI strings and the injected `settings.toml` comments say, in plain words, what happened
  and what the member can do about it, as easy to follow as the fact allows. None of the code's
  or the docs' own vocabulary reaches them: no disposition names (`DropExport`), no pointers into
  `docs/`, no internal field or type names, no legacy tool names; a file, folder or setting the
  member handles is named as they see it. Values the program spells for itself (a rules file's
  `attacking_prowess` or `a_positions`, a violation kind's `FieldedNotA`, a `{:?}` print) are
  shown as the game names them (Attacking Prowess), on the command line too: those spellings are
  for the program, and rule makers read the game's names as members do. Members who cannot follow a message ask in the cup's
  chat instead of fixing the export, which is the cost the rule exists to avoid.
- **That text flows naturally**, as a person would say it: whole sentences in ordinary word order,
  a cause joined to its effect with *because*, *so* or *although* rather than facts stacked behind
  semicolons and colons, and no shorthand from the code ("gating", "widgets", "targets"). Correct
  but dry: "This save is PES 17; the selector targets PES 2019. The save keeps its own version:
  its widgets and gating stay PES 17's." Natural: "Although the sidebar is set to PES 2019, this
  save is from PES 2017, so the editor will keep treating it as a PES 2017 save." Members read the
  dry version twice and still wonder what to do. When you review a change that adds such text,
  read each new line aloud.
- **When you reword a text, keep the words the maintainer chose.** Before you change a label or a message
  only so that it reads better, look for the commit that wrote it (`git log -S"<its words>"`), and search
  `DECISIONS.md` to see whether its words were chosen. A pass over the windows' texts once undid a button's chosen words.
- **Text built from a count or a list is read in every case it meets**: none, one and
  several, and with the thing it names absent. "Each of the 1 official CPKs" and "Tick any you
  want deleted" above a list with no box to tick were each written for the common case alone.
- **The Effect of a catalog row holds for every case its When covers**, and texts that state a
  rule carry the rule's exceptions as the code has them. When you widen a When to more cases, read
  its Effect against each of them. "A `Full` export" once stood in three texts for a
  check the code runs on team exports alone, so a referee export read as covered.
- **People read help topics in pieces, one subject each**: paragraphs hold one subject in a
  few sentences, topics with several subjects give each its own subheading (a line of bold
  text alone, `**Teams and players**`, which the window and the drafts draw alike), and
  parallel items (a menu's entries, a dialog's options, the steps of a procedure) are a list,
  one item per line. When a paragraph runs through five facts one after the other, it reads as one
  long line in the help window's wide pane, and members scanning for one fact find none.
- **No em dashes in text a user reads**: the README, the help chapters, message catalog text,
  UI strings, the comments injected into `settings.toml`/`config.toml`/`materials.toml`, the Team
  creator's `README.txt`. Use a comma, a colon, parentheses or a new sentence. The character has
  become a tell for machine-written prose and readers react to it, not to the sentence; the
  internal documents (plans, worklog, decisions) are not held to this, but new text there should
  not add to the count either.

## Testing and verification

The gates, run before claiming anything is done:

```
just gates
```

The root `justfile` is the one definition of the gates (`just line-endings`, which fails on a
tracked file whose working copy has other line endings than `.gitattributes` asks, `cargo fmt
--all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, the tests `cargo test
--workspace` builds, run four binaries at once by `scripts/gates/run_tests.py` and then the
doc-tests, `cargo check --target wasm32-unknown-unknown` for `studio_core` and every lib crate,
and `just acceptance`, the acceptance-ID scanner in its `report` mode, and `just doc-pointers`,
which fails on a section pointer (a document's path or a root document's bare name, then the
quoted title) whose section is gone, whose file is gone where a missing file is a problem (the
pointer stands in `docs/` or `AGENTS.md`, names `docs/`, `plans/` or `spec/`, or names a root
document bare), or which names the gitignored `.tmp/` no clone has, and `just
comment-refs`, which fails on a comment in one of the pointer forms that the bullet "A
comment stands on its own" names, and `just
colour-literals`, which fails on a colour written from literal values outside
`studio_core`'s `theme.rs`, whose palette gives each colour its light value, and `just
corner-radius`, which fails on a corner radius written as a number outside that same file, and
`just wait-bounds`, which fails on a script test that bounds a wait by other than 120 seconds
or asserts how long a step took ("A test fails, it never hangs" below), and `just
draft-save-layout`, which fails when the drafts' table of where each version keeps its save
(`docs/prototypes/save_layout.js`: the game folder, whether an account folder comes first, the
file name) differs from `pes_savefile::save_layout`'s, or when another draft spells a save
path itself, and
`just commit-messages`, which checks the message of every commit since the base it is given, "Commits"
below), and CI runs the
same recipe, so the list cannot drift between this document, the local run and CI. The test gate
runs each binary whole, its tests on libtest's threads, several binaries at once: `cargo test`
alone runs them one after another, leaving cores idle behind each binary's slowest test (277 s
against 176 s, 2026-10-25), and `cargo nextest`'s process per test was slower still on Windows,
where every test binary starts through the memory-cap wrapper. `just gates-changed [base]` runs
the same gates with the test gate over the packages the working tree changes since `base`
(default `HEAD`) and every package depending on them; a changed file outside every package,
`docs/`, the root's `*.md`, the mutation runs' exclusion files and the scripts no test run goes
through (every script but the runner and its memory-cap wrapper: no Rust test reads one, and the
scripts' own `*_test.py` the gates list run whatever changed) runs every package's tests, since
the toolchain, `Cargo.lock`, `.cargo/` and `resources/` reach them all.

How often each runs. For commits that touch only `docs/` or the root's `*.md`, run `just
doc-pointers`, `just acceptance` and `python scripts/gates/doc_readers.py <changed path>...`,
which tests the crates that read one of those files; those that touch a draft (`docs/prototypes/`) also get
the drafts bundler's test. The commit wrapper ("Commits" below) runs the quick ones of the
gates by itself, each on the commits that change a file it reads, as the `[commit]` table of
`bonsai.toml` lists them: drafts are often pushed for the maintainer before a checkpoint, and
broken pointers otherwise fail the next checkpoint long after. Merges run none of them,
since the commits they bring in each passed them. For code commits, rerun in the real workspace the changed
packages' own tests (`cargo test -p <each>`), `cargo clippy -p <each> --all-targets -- -D
warnings` and `cargo fmt --all --check`: the sidekick's pasted runs are a claim, and these are
the checks a slice's own change fails first. When a commit changes a help topic or a catalog
row, also run `just draft-help` and commit `docs/prototypes/help.js` with it: the drafts
read that file, and a test in `studio`, which a tool crate's own tests never run, fails until
it matches the build. When a commit adds or changes a test of printed
text (a log file's lines, a command's output), also run that test on Linux before it merges
(the development cycle runs it on the VPS, `tend remote_gates cargo test -p <crate> <filter>`;
every `tend` command in this file is the cycle's): the checkpoint's gates run on Windows only, and
printed text differs between the two (the program is `UTW` on Windows and `utw` on Linux, which
one log-file test spelled wrongly until CI ran it). `just gates-changed <the last commit it passed
at>` runs once over every commit since, at a checkpoint: the end of a surface's review loop,
right before its mutation run ("Mutation runs" below), which then starts from a tree known
green; a worklog step's close; a merge of another branch. The full `just gates` runs before a
release build, and CI runs it on every push. Checkpoints are `gates-changed` and a mutation run
(`tend mutants_diff`) since the last commit that passed one; the development cycle runs the two
as one command and records that commit (`RUNBOOK.md` "How the work runs"). `main` is pushed only
up to a commit that passed, so CI is never a stretch's first full run: a push of commits no checkpoint had gated
once went red on a broken doc pointer. Failures a
checkpoint finds in a dependent package are fixed by a commit of their own (or an amend of the
newest unpushed one) naming the commit that caused them: the history stays local until the push,
so a later find costs a short search over a few small commits, while running every dependent's
tests on every commit cost minutes of the whole machine each time once the suite passed 5000
tests (2026-10-27: one commit to `studio_core` ran all 32 packages' tests). The other recipes are
the project's repeatable sequences, each of which the plan names somewhere: `just deps-check`
(guardrail 4, the `fmdl`/`pes_model` denylist, plus the `cargo deny` license allowlist and
the crates allowed to compile C, "Dependencies" below; see
"License" in the core spec; run it right after any change that adds a package to `Cargo.lock`, a
transitive one included, because `just gates` does not run it: adding `eframe` once brought two
`BSL-1.0` crates that only CI saw), `just acceptance strict` (the scanner's converge mode, under
"Requirements"), `just parity` (the two Red-parity tests alone, `tests/parity.rs` and
`tests/parity_prefox.rs`, which `just test` also runs), `just bindings` (the `maturin` build of
`python_bindings`), `just release <version>` (the portable Windows release bundle, Windows only),
`just citation-audit` (the citation audit, below), `just gpu-tests` (`dds_convert`'s GPU
encoder tests: the one sanctioned `#[ignore]`, each with the reason `"needs a Vulkan or Metal
GPU"`, since no CI runner has one; whoever changes `dds_convert`'s `gpu` module runs them on a
machine that has one before it lands, and the review pastes their result). `just --list` shows
them with a one-line description each.

On Windows every binary `cargo test`, `run` or `bench` launches goes through
`scripts/gates/test_runner.cmd` (`.cargo/config.toml` `runner`), which caps each process at 6 GB with
a Job Object. Windows has no OOM killer: an unbounded allocation (a mutant, or the same bug
written by mistake) would otherwise page the machine down until some unrelated program's
allocation failed. At the cap the test's own allocation fails, it aborts (`0xC0000409`), and the
runner prints `test_runner: <exe> hit the 6G per-process memory cap`. The largest normal test
binary peaks under 0.5 GB (`pes_savefile`, 2026-09-29). rustc is not capped, so the cap cannot
turn a mutant unviable. The memory cap of the mutation driver's shards on the VPS (the host's
available memory less a reserve) is another kind of cap: it covers a whole shard (builds, both
workers, page cache), this one each test binary alone. Linux relies on the kernel's OOM killer,
except in those shards: each runs every test under `prlimit --data` at the same 6 GB, since the
cgroup's kill of one runaway test also took the other worker's build.

The `.cmd` runs the compiled runner, `utw-test-runner` (`crates/dev/test_runner`), when it is
installed in cargo's bin folder, and `scripts/gates/test_runner.py` otherwise, as on CI. Install
it with `just install-test-runner`, and again after a change to `crates/dev/test_runner`, since
the `.cmd` runs whichever version is installed. nextest starts a process per test, and the
compiled runner starts in half the time Python takes (36 ms against 77, on an idle machine)
without Microsoft Defender scanning Python's library at every start.

Rust tests that need a folder of their own get it from the dev crate `test_scratch`:
`fresh(parent, name)` makes `parent/name` fresh and empty. `fresh`'s doc says when the folder
is removed and when it is kept for reading; tests that fail by returning `Err` end without
a panic, so their files are not kept. `name` is one plain folder name, unique among the tests
under the same parent: run at once, two tests sharing one would empty each other's folder.
The parent is under `target/` (`build_folder()` in a unit test, `CARGO_TARGET_TMPDIR` in an
integration test), never the system temp folder, so each checkout keeps its own. Because the
name is fixed, the test's next run empties a kept folder.

The gates hand every test a temp folder that is not its own real path
(`scripts/gates/temp_alias.py`). Each script's tests get it through the justfile's
`script_test`. The Rust test binaries get it from `run_tests.py` because the code they test
may use the system temp folder, although a Rust test's own folders are under `target/`. On CI runners the temp folder is named by something other than
its real path (an 8.3 short name on GitHub's Windows runner, `RUNNER~1`; a symlink on macOS),
while on developers' machines it is its own real path. Tests that compared a temp path as it was handed out
with one the code resolved therefore passed every local gate and failed after the push
(2026-11-12, the census tests, and not for the first time). Reached through a link, a junction
on Windows and a symlink elsewhere, the same tests fail at the checkpoint. Such tests resolve
their temp folder before they build paths from it (`Path(tempfile.mkdtemp()).resolve()`), or
compare both sides resolved (`canonicalize` in Rust, as the running-PES probe's test does: the
system names a process's file by its real path). A bare `cargo test -p <crate>` gets the
machine's own temp folder, and not the link, which only the gates get.

CI runs the script tests on Linux as well as Windows, so tests build every path they check
from such a folder with `Path`, and never spell one (`C:\x\tree`): on Linux a spelled Windows
path is a relative name with no separator in it. So run script tests on Linux before you
commit them: on Windows, `just test-wsl <test>...` runs them in WSL's Ubuntu with CI's Python
packages (with no test named, every script test `just test` runs), and `just gates-wsl
[commit]` runs the whole `just gates` there on a commit. Their first setup is the one
`just release-wsl` needs. In a worktree, `just test-wsl` first rewrites the worktree's `.git`
file, its link to the git folder, with a relative path: git on Windows writes a Windows path
there, which WSL's git cannot follow. Worktrees on another drive than their git folder (behind a
junction to another drive, say) have no relative path to it, so their link names the git
folder by its WSL path until the run ends, and git on Windows cannot use those worktrees
meanwhile. While `just test-wsl` runs, commit and merge nothing in the tree it tests: its tests
that read HEAD fail when HEAD moves. Run scripts that start processes on Linux
before you commit them as well: Windows never forks, so a `preexec_fn` called from a worker
thread, which can deadlock on Linux, shows nothing there.

Script tests run only where they are named, so give each new `*_test.py` its line in the change
that adds it: in the justfile's `script-tests` recipe, which `test` and `test-changed` start
with, or in a gate's own recipe when it tests that gate. Tests that need a package CI does not
install are a check of `bonsai.toml` instead, run by the commits that change what they test.
`scripts/gates/wsl_tests_test.py` fails on a tracked test that none of them names, so scripts
that are no test have another name.

The temp folder link's path is also longer than the machine's own. So view tests that draw a temp path on
screen and measure the layout give it a path long enough to wrap whatever the temp folder is
(a deep folder under it), never the temp path as handed out. A test that measured the "Saved to"
line passed in the sidekick's tree and failed at the checkpoint (2026-11-23): the gate's
longer temp path wrapped the line.

Rules for the justfile, so it stays a command list and not a second build system:

- Recipes are lists of commands, never logic. Anything with a branch or a loop is a Python
  script under `scripts/`, and the recipe calls it. Reading the justfile top to bottom must tell
  maintainers exactly which commands run, in which order.
- Recipes run under `sh` on Linux and CI and under PowerShell on Windows (`set windows-shell`;
  Git for Windows' `sh` is not on PATH from a plain PowerShell, and putting its `usr/bin` there
  shadows `find`, `sort` and `link.exe`). Two shells means recipe lines are bare commands: no
  pipes, no redirection, no quoted arguments; an argument that needs quoting goes into the script
  the recipe calls. The one exception is recipe parameters, which the caller supplies and the
  script cannot hold: they go through just's `quote()` (`{{quote(interpreter)}}`), a
  single-quoted literal both shells read as one argument, so paths with a space stay whole.
  Its escape for an apostrophe is the POSIX `'\''`, which PowerShell does not read, so on
  Windows parameters containing `'` still break the recipe. That is also what makes the PowerShell false-failure trap below not apply to
  the gates: `just` stops at the first non-zero exit.
- Nothing hardcodes `target/`: a developer may have moved the target directory (`build.target-dir`
  in a global cargo config), so recipes that need a built artifact ask cargo where it is
  (`cargo metadata` → `target_directory`, or `cargo build --artifact-dir`).
- `just` is a developer tool, installed like rustup (`cargo install just`; CI installs it too); it
  is not a workspace dependency and does not appear in "External Dependencies". The cargo commands
  keep working without it; the justfile is the definition, not a requirement to build. `maturin`
  (`pip install maturin`) is the same kind of tool for `just bindings`; `scripts/gates/bindings_check.py`
  runs it and reads the wheel path from its output, so the recipe never hardcodes `target/wheels`.
  So is ruff (`pip install ruff`), a Python analyzer: the commit wrapper runs `ruff check` on a commit that changes
  a script, and `ruff.toml` says what it looks for.
  Pillow and psutil (`pip install pillow psutil`) are the same for `just test`: the drafts
  tooling's tests (`scripts/drafts/draft_compare_test.py`) measure text ink in images through
  Pillow, and `scripts/builds/clear_caches_test.py` tests a check that reads processes through
  psutil. When a script test that joins `just test` needs any other package, add the package to the
  `pip install` line of `.github/workflows/ci.yml` in the same commit, or CI's gates fail on
  the import. Node.js is needed the same way: `scripts/pages/roadmap_test.py` runs the
  roadmap page's layout script (`roadmap_layout.js`) under `node`, so install Node.js 14 or
  later (nodejs.org, or the system's package manager): the tests use `??`, which older
  versions cannot parse. Ubuntu 22.04's own is 12, so `scripts/release/wsl/setup.sh`
  installs 20. GitHub's runners already have a recent one, so CI installs nothing for it.

Requirements:

- Every `format/` module has a round-trip test on real file fixtures: parse → write → parse must be
  equal, and for `format/`-only paths the bytes must be identical. `binrw` derives that compile
  prove nothing about offsets, widths or endianness; fixtures and independently decoded fields do.
- Fixtures live in each crate's own `tests/fixtures/`. Real PES-derived files may be committed,
  kept minimal so cloning stays fast: the smallest file that exercises the code path, one per
  format variant rather than one per team, an FPK or FMDL rather than the CPK that held it, reuse
  before adding. Copy a small sample needed by several crates; ask before duplicating a large one.
- **A test gives an export only the files it is about, and `test_exports` adds the rest.**
  `aesthetics_export::test_exports::missing` lists what an export still lacks to pass the
  checks every export must pass: some content (`export_empty`), a `Full` team's logo
  (`logo_missing`) and, from PES 2017, every team export's portraits (`portrait_missing`).
  Tests that write an export on disk write their own files first, then call `complete` once per
  export:
  `Sandbox::complete` in the Compiler's CLI tests (`complete_for` for another PES version or a
  requirement turned off), `test_files::complete` in its unit tests. Tests that never touch
  the disk build a `TestExport`. Tests of one of those checks turn its requirement off with
  `without`. Only tests that assert one finding and nothing else about the export (no whole
  message list, no clean exit), or that read a fixture export as it is (the tracer, a
  parity golden), may build their export wholly by hand. To add a requirement, add a `Requirement`
  variant and its rule in `missing`, plus a `CleanFiles` field when its file has a format the
  Compiler reads: every test that completes its exports then gets the file.
- New behavior comes with a test that fails before the change and passes after. Regression tests
  that pass on the old code have not demonstrated the bug. Tests of a write first assert their
  premises: that the target does not already hold the value they expect (`assert_ne!` on the
  value before the write), and that their setup changed what it meant to change. Where a
  fixture's value coincides, a skipped write passes the test: a review once found a test that
  swapped two roster slots without moving the player it patched.
- **A test fails, it never hangs.** Loops that wait for a condition (frames until a state
  shows, Ctrl+Z until the undo stack is empty) have a bound and panic past it, naming what
  never happened. Broken code then fails in seconds; unbounded, it spins until the mutation
  run's timeout: one such helper once hung ten mutants for 17 minutes each. Bounds on a wait
  for another thread or process (a worker's reply, a child process starting) only stop a hang,
  and never measure speed, so they are the same 120 seconds everywhere: with a tighter one, 5 or 10
  seconds, the test fails under a loaded full-suite run. Waits meant to run out, windows in which a
  wrong outcome must not show, are no such bounds, and say so with a
  `# waitbound: <why>` comment on their line or the line above; in Rust tests, which no gate
  reads, a constant kept for such windows alone carries it once, above its definition
  (`// waitbound:`). `just wait-bounds` fails on
  any other bound in a script test, and on script tests asserting how long a step took.
  Past 180 seconds tests fail in every run, whatever they are doing, so a loop in the code
  under test that never ends fails them too:
  - every nextest run stops the test (`.config/nextest.toml`), the mutation runs included
    (the coverage map runs each test itself and keeps its own cap, since it only records
    what a test reaches);
  - the gates' runner, `scripts/gates/run_tests.py`, runs each binary whole under libtest,
    which cannot stop a single test, so it stops the binary when a test libtest reported
    still running at 60 seconds has not ended by 180.

  Script tests have a limit per file instead, since a file's tests run as one process:
  `scripts/gates/temp_alias.py`, which runs each of them for `just test`, stops a file still
  running after 15 minutes, with the processes it started, and fails it, well above the
  slowest file's few minutes. The Rust
  limit is above the 120-second waits, so a wait that gives up still fails with its own
  message, and far above the slowest test under load. Mutation runs therefore file a mutant
  whose test ran past it as caught, as the gates would fail the same change.
- **Tests never race a worker thread or an earlier frame.** When a view hands work to a
  worker thread (a Live AATF check, a comparison), test it with the reply delivered when
  the test says so, never by drawing frames and counting on the worker to have replied, or
  not yet: under a loaded full-suite run the order of the two is not fixed. Holding the
  pointer so that no check starts was the earlier answer, and a test built on it still
  failed under load. Read the geometry a test acts on (a popup's edge, a row's place) in
  the frame it acts in, never in the one before. Tests that pass only on an idle
  machine are broken, not flaky: the fix is never a wider assertion, a sleep or a retry.
- **Threads that meet at a barrier stay there until every read is done.** Tests whose
  threads read each other's state hold them all at a second barrier until the reads are
  over: otherwise the thread that finishes first undoes its state, and the test fails under one
  machine's scheduling only. Threads that can panic before they reach the barrier signal
  through a channel instead, whose receive fails when the thread dies, since a `Barrier`
  waits for a dead thread for good.
- **Python tests stop a loop that runs until stopped with a `BaseException`.** The catch-all of
  such loops prints the error and goes on, so it swallows an `Exception` and the suite
  hangs.
- **Test a kill through the real chain**: the wrapper script, the runner and the
  binary. On Windows, killing a `.cmd` wrapper ends its `cmd.exe` and leaves the program
  under it running, which a stand-in one level deep cannot show.
- **Headless GUI tests find a widget where it alone answers, and read a style from what
  is painted.** When an entry shares its label with another widget, look it up in a frame where
  only that entry carries the label. When a style is given to part of a text (a monospace span),
  assert it on the painted shape, since the AccessKit node holds the plain string.
- **Shared widgets are tested in their own crate**, their placement and their closing included.
  Mutation runs work one crate at a time, so widgets tested only through the tools that
  use them are found untested there.
- **Tests never reach the developer's own files.** When the default of a setting finds something on
  the machine (`savefile_path = auto` walks Documents\KONAMI, `pes_folder_path` names the real
  install), every test context that runs the tool sets it to a path under the test's own folder:
  the crate's CLI sandbox and its in-process `tool_context` alike, inserted before the
  tool's defaults are merged in (a default already merged is not replaced). A context that
  missed this once let three GUI tests apply their patch to the maintainer's PES 21 save.
  Machine state is held to the same rule: tests get the running PES games (the process list)
  through the tool's probe, which they set, and never read them directly. Tests of a script
  that writes or deletes real files confine what the script could reach, not only the paths
  the test built: the script runs with its working directory in the test's folder, a table of
  real paths it reads is replaced whole (`mock.patch.dict(..., clear=True)`), and a fake for
  the machine (a running game) answers for the fixture's name alone, so a wrong version
  fails inside the sandbox instead of reaching the real thing.
- **Tests are code.** "Code style" holds for them as for the code they test: they read cleanly,
  and they carry no bloat. Scenes, input sequences and sets of checks that two tests share
  live in one helper of the test module, named for what it does, and each test keeps only its
  own premises and assertions; new cases of an existing test's behaviour are rows in that
  test's table of cases (the `for (at, up, stored, ...) in [...]` shape), not a copy of its
  body. Before writing a helper, use the crate's own (`test_support.rs`, the test module's
  shape and node finders). GUI tests need a scene and a few frames for each assertion, so
  copied setup multiplies fastest there: one slice copied fifty lines of the lit-area test into
  a second one, until review moved them into `held_dims` and `check_dims`.
- **Tests spend their time on what they check.** Whole-crate mutation runs rerun each test
  for every mutant whose lines it covers, a thousand times or more for the heaviest view
  tests, so a second wasted in one costs the run about a quarter of an hour. Three shapes keep
  headless view tests cheap:
  - Waits on egui's clock are one frame. The view reads a pause (the undo run's, a dialog's
    rest) off the input time, and `wait_out` draws one frame that moves the clock past it,
    rather than a frame per 1/60 s, each drawing the whole view; `Headless::frame_after`
    gives a frame any other step (a wheel's delta drains in frames of 0.1 s). Frames are
    counted only where the code under test counts them. Scrolls take two clock steps:
    egui sets a scroll's target at the end of the frame that asks for it, timed from that
    frame's clock, and moves toward it only from the next frame, so a single step can land
    on the asking frame and start the animation rather than end it. egui's scrolls move at
    most 0.1 s a frame, and its animations (a window fading in, a header opening) at most
    the frame's `stable_dt`, which is the predicted 1/60 s when the frame before asked for
    no repaint. One long step leaves them midway, so the shell's tests wait them out with
    `clock_settled`, frames of 0.1 s until its time is spent.
  - The input is the smallest that keeps the case, with a premise that it does: three teams
    for a test of their order, thirty for a list that must overflow (asserting its scroll
    bar), not every team of the save.
  - Screens of one kind share one opened save: each is closed the way a member closes it,
    and the next opens only once a frame shows nothing left over the view.
- **Acceptance IDs.** Each tool plan has an "Acceptance" section listing that tool's user-observable
  behavior as scenarios with stable IDs, written before the phase that delivers them (procedure in
  `RUNBOOK.md` "Before a tool phase"). Format, one entry per behavior:

  ```
  TC-KIT-03  GIVEN a kit folder without colors.txt
             WHEN the export is compiled
             THEN kit colors are derived from kit.dds AND finding kit_colors_derived is emitted
  ```

  `TC` is the tool's short code (`TC` Compiler, `SE` save editor, `EU` export upgrader, `SC`
  stadium compiler, `MP` music player, `ME` music export editor, `MT` match tracker, `KC` kit config
  editor, `RA` refs arranger, `BC` balls compiler, `PA` player aesthetics editor, `RE` ruleset
  editor; `ST` the shell,
  which is no tool: its scenarios are in `plans/core/gui.md` "Acceptance"), `KIT` an area
  within the tool, the number never reused once assigned; withdrawn scenarios keep their ID with
  the text `withdrawn: <reason>`. Withdrawn lines may leave their spec only for
  `spec/withdrawn_ids.md`, copied there as written first: areas whose every scenario is
  withdrawn move whole, and runs of consecutive withdrawn IDs in a live area become one range
  line in place (`TC-BIN-25 to 33  withdrawn: <reason>`), so the area's numbers taken stay in
  sight where its next scenario is written. The acceptance gate reads both, and fails a range
  whose lines the file lacks. Scenarios describe observable outcomes (files written, findings
  emitted, savefile fields set, CLI output), never internal structure; if the implementation could
  change without the scenario changing, the scenario is fine. Behavior defined by a fixture or the
  parity standard (byte-identical CPK, format round-trips) is not restated as a scenario.
- The test that proves a scenario carries the exact ID in a `//` comment on the line above the
  `#[test]` (`// TC-KIT-03`), so `rg TC-KIT-03` finds both the requirement and its proof; the
  function name is free to be descriptive. One test may prove several IDs (`// TC-KIT-03,
  TC-KIT-04`, or one ID per comment line, all directly above the `#[test]`); one ID may need
  several tests. Scenarios without a citing test are what the phase-closing converge audit looks
  for.
- Every test of a tool's CLI suite (`crates/tools/<tool>/tests/cli/`) cites at least one
  scenario. The suite runs the tool end to end and observes what a member sees (findings, the
  files written, the exit code), which is what scenarios describe, so a CLI test citing none
  is behavior the Acceptance section does not state: add the scenario, or widen the one the
  test varies (another engine, file kind or not-found case); a test pinning a past bug cites
  the scenario of the behavior it protects. Unit tests cite none: they check internals, which
  scenarios never describe, and a citation is read as proof of the scenario it names. The
  scenarios then read as the tool's whole behavior, without the plan files or the code. The tests of
  GUI scenarios are not unit tests in this sense, though they sit in the crate's own
  tests: they drive the view or the shell headless as the member does (a frame, a click, the
  setting the sidebar writes) and observe what the window shows, so they cite their scenario.
- When no automated test can prove a scenario (GUI interaction, a native dialog, a running PES), mark
  it `manual` after its ID in the Acceptance section. Its proof is a line in the worklog's
  converge step (`TC-GUI-17 manual: checked 2026-11-02, <the build's version or commit>, <what was
  done>`), and the converge check
  treats that line as the citation; collapsing the phase's step list keeps these lines. When the
  behavior changes, the check is owed again. Prefer
  an automated proof whenever the UI toolkit allows one; `manual` is for what it does not.
- `scripts/gates/acceptance.py` checks both halves. Every mode fails on a citation that proves nothing:
  one naming an ID no scenario defines or a withdrawn one, an ID-only `//` comment not directly
  above a `#[test]`, a comment line above a `#[test]` that starts with IDs and goes on after a
  colon, a comma or a bracket (`// TC-KIT-03: prose`, which the scan cannot read as a citation, so
  its scenario would stay unproven), a test of a tool's CLI suite
  (`crates/tools/<tool>/tests/cli/`) that cites no
  scenario, a manual check of a scenario not marked `manual`, an ID defined twice, or
  an Acceptance-section line that starts with an ID but is not a scenario. `report` (gate 5)
  lists unproven scenarios without failing, since an open phase's scenarios precede their
  tests; `strict`, run at converge, also fails on each of them. Strict checks every scenario in
  the plans: written just in time, they all belong to the closing phase or an earlier one, and
  an earlier phase's proof that disappeared is a regression.
- **Citation audit.** `acceptance.py` proves a citation names a live scenario, not that the
  test proves it: a test checking a case its scenario does not state passes every gate, and
  the scenarios stop reading as the tool's whole behaviour. `just citation-audit` asks SubQ
  Snap (a decision model with a 384K-token window, hosted by Subquadratic) of every (scenario,
  citing test) pair whether the test proves the scenario, given the scenario's text, the test
  and the functions of its own file it calls, and lists the pairs under P 0.2
  (`snap.out/citations.md`, gitignored). Measured on 2026-10-17 (`DECISIONS.md`): the 732
  citations then in the code against the same tests paired with a neighbouring scenario they
  do not cite, AUC 0.995; 32 flagged, the three read in full all real (a refusal test citing a
  filter scenario, a deadlock regression citing the determinism scenario, a gloves-ID test
  citing a boots-ID scenario), and both citations the project had removed as wrong scored
  under the threshold. Measured again on Snap 1.2 (2026-11-14), the same pairs: AUC 0.997,
  33 flagged at 0.2, the threshold that flags as many as the preview's 0.3 did, since 1.2's
  probabilities run lower; the threshold is measured again whenever the model changes.
  Every cited scenario had a test above 0.5, so a flag says a test checks an
  unstated case, never that a scenario is unproven. It runs at a phase's close (the
  design-health pass) and before every review round over code (`RUNBOOK.md` "Review rounds"),
  never as a gate: it needs the network and a key, read from
  `SUBQ_API_KEY` or the file `STUDIO_SNAP_KEY_FILE` names, outside the repository (one key
  a line, spent in order: a key the service refuses is left for the next). The lead
  runs it and rules each flag like a reviewer concern, its row (the report prints it) going
  into `scripts/gates/citation_rulings.md`: accepted, the scenario is widened, a scenario is added,
  or the test's citation moves to the scenario it proves; rejected, with a one-line reason.
  Run again after the ruling, the audit prints the day's rulings counted (rows, accepted with
  the scenarios they widen, rejected), and a worklog line or commit message reporting them
  copies those numbers rather than counting by hand. Pairs flagged again after their widening
  get a row of their own.
  Answers are cached by state (`snap.out/cache.json`), so a second pass pays for changed pairs
  only; a full pass sends about 1.5M tokens ($0.06). The cache is ignored by git, so a
  worktree has none of its own: an audit there starts from main's cache copied in, and the
  worktree's cache is copied back to main once the audit has run.
- Code must build on Windows and Linux. No external converters or runtimes (texconv, 7z, ffmpeg,
  libmpv are all replaced in-process); the only subprocesses are the ones the plan names (Blender,
  PES, the elevated self-relaunch).
- **Mutation runs.** The gates prove the tests pass; they do not prove the tests would fail on a
  wrong implementation. `cargo-mutants` measures that directly by rewriting one function or
  operator at a time and rerunning the tests, which `cargo-nextest` runs (`cargo install
  --locked cargo-nextest`); a mutant the suite does not catch ("missed", a survivor) may be an
  assertion nobody wrote, which its triage (below) decides. Runs are never a gate, since a
  whole crate's can take hours. When each run is due, and the driver that runs them beside the
  work, are the development cycle's; without the cycle, `cargo mutants -p <crate>` runs one by
  hand. The cycle installs cargo-mutants 27.1.0
  with a fix not yet released: the released 27.1.0 applies no name filter to the mutants that
  delete a struct field, so an `exclude_re` entry never reaches one, and a run on that version
  tests every such mutant an entry excludes.
  Every survivor is triaged into one of three: a missing test (write it, or a worklog step), an
  equivalent mutant (the mutated code computes the same value; its pattern goes into
  `.cargo/mutants.toml` with the equivalence named, so that file is the list of what the runs no
  longer measure), or unreachable code (a design finding). Survivors with no bucket are review
  findings, not a number to accept. When you write a missing test, drive the mutated line through a caller that
  reaches it in real runs, with the input that caller passes: mutants whose change no such
  caller can observe are equivalent. The test must also fail on the wrong version a person would
  write there (the boundary's other side, another order, another field): failing on the
  mutant alone proves only the mutant.
  What a clean run cannot vouch for: `cargo-mutants` rewrites operators, a `!`, match arms and
  guards, a field, and a function's whole return value; it never edits a literal, removes a
  method call or cuts a loop short. So the cycle's runs also run six such kinds, which `crates/dev/extra_mutants`
  lists, their survivors in the same lists tagged with their kind and triaged the same way:
  `literal` removes one alternative of a `matches!` or one element of a literal list a `split`,
  `contains` or similar method decides by; `normalize` removes a `.trim()`-style or
  case-changing call, or makes `eq_ignore_ascii_case` an `==`; `order` drops a statement that is
  a `sort*`, `dedup*` or `reverse` call; `call` drops any other statement that is a method call
  alone, made for its effect (a repaint asked, a message sent, a shape painted); `bool` flips a
  `true`/`false` argument or struct field, the flags that land in a written file and that
  cargo-mutants never touches; `first` ends a `for` loop after its first item, which finds the
  tests that have one of a thing where the code handles several, and which the driver runs over
  changed lines alone.
  Equivalent extra mutants go into `.cargo/extra_mutants.toml` with their reason, matched by
  path, kind and whole description (no line number: a description names its function and its
  site, the field, or the call and its receiver). So do survivors that only an OS or a device
  no test run drives can see (a blocking dialog, a GPU, a real crash), with their `why` naming the
  test or manual scenario that covers them: no test could kill them, and kept in, they return at
  every run. Entries that match nothing in their crate are reported as stale exclusions among
  the survivors, since the code under the ruling changed. Only a run that lists the crate's
  extra mutants of the entry's kind reports them, and a diff run lists those only when its changed
  lines hold one, so stale entries can wait several runs. The driver's runs leave out the
  lister's other kind (`guard`): too few of its survivors were real gaps. `tend extra_mutants
  <crate>`, run by hand, runs every kind but `first` unless `--kind` names some.
  The cycle's runs share a crate's mutants with a Linux machine. Mutants missed there (not
  timeouts), an extra kind's included, whose only catching test is `#[cfg(windows)]` or whose
  code only Windows compiles are rerun on Windows when their job finishes, and the outcome on
  Windows replaces the other. `.cargo/mutants_windows.toml` lists that code by file and
  function, with the Windows-only code that needs no row and the tests only Windows runs; its
  comments say what each table holds. At each commit through the commit wrapper that changes a
  Rust file under `crates/` or that list, `tend mutants_check --windows` scans the crates and
  fails on Windows-only code or a Windows-only test that no table accounts for. `tend mutants_check --census` lists each row's mutants as both tools print
  them. It fails on a `whole` row that no listed mutant matches, and on a function of any other
  row that no matched line names: run it after changing a row. Each failure is answered in the
  file. Correct stale entries. Functions and files that hold no Windows-only mutant leave
  their row, and so does each `catches` item naming them; when the scan hits one, it goes to
  `[[exempt]]` (a function that only a `catches` item put in the row has no hit to exempt).
  Guards that refuse an input the standard library would accept (a leading `+`, which
  `u8::from_str` takes) still get a test of their own when written: no run will ask for it (the
  color grammar once had none, with all its mutants caught).

## Dependencies

Only crates listed under "External Dependencies" in `spec/core/README.md`, or in
`plans/core/README.md` for what is not built yet, are pre-approved. Anything else,
including "just a small helper crate", is a question for the user, with the reason and the
alternative considered. The one exception is a crate the project needs because it replaces a lot
of code we would otherwise write (a glTF codec, an audio decoder), never a convenience that a few
lines of `std` cover. It counts as approved: whoever leads the work adds it to the plan's list with
a decision entry that says what it replaces, and names it in the report, so that the maintainer can
still refuse it. Prefer versions published at least a week ago; no floating ranges.

**The shipped build is pure Rust by default.** Crates that compile C or C++ for a release
target (a build dependency on `cc` or `cmake`) need the maintainer's ruling, with the
reason a pure-Rust choice falls short, and are then listed with that reason in
`scripts/gates/c_crates.py`, which `just deps-check` runs: it refuses crates that are not
listed, and listed ones nothing needs any more. The list holds `ring` (the update check's
TLS crypto) and `wayland-backend` (which declares `cc` and compiles nothing as built here).
The gate does not catch crates that link a system library instead of compiling one (OpenSSL
through `openssl-sys`). Ask about those all the same.

## Commits

Nothing personal about the maintainer goes into a tracked file or a commit message: where
they are or will be, when they are away or free, their health, accounts or plans. When work waits on
the maintainer, write what it waits for ("until the maintainer starts it"), never
why. No tracked file or commit message names a project that is not directly related to
this one: the legacy tools, the game and the tools this project is built with are related,
and anything else the maintainer or a contributor works on is not.
Pushes publish both, and the history keeps what a later commit removes.

The first line is `type(scope): summary` (Conventional Commits), scope being the crate or area
(`fix(vtree): ...`, `feat(studio_core): ...`, `docs(plans): ...`, `chore(workspace): ...`; a
multi-crate step uses its phase, `feat(phase2): ...`). Types: `feat`, `fix`, `docs`, `test`,
`refactor`, `perf` (a change made for speed or memory that changes no behavior), `chore`
(workspace, dependencies, CI, the gates) and `merge` (a merge commit, its scope the area the
merged branch changed). The first line is at most 120 characters: it is what `git log
--oneline` and every tool's history view show, and a subject that lists every change of the
commit is a body written on the wrong line. Worklog step tags (`4.y-sub b3b4c`) go in the
body, not the first line: the first line is for what changed. Summaries naming something done
put every verb in the imperative (`docs(worklog): audit the open 0.0.1 boxes; close s, x and y4
as done`), never in the past participle (`the open 0.0.1 boxes audited; s, x and y4 closed as
done`), which reads like verse; summaries stating what the code does from now on keep the
present tense (`the drafts name the suite Unlimited Tool Works where the preview does`). The body
says why, not what; the diff says what. This is for maintainers reading history (`git log --grep
'^fix('` when bisecting), not for members: `CHANGELOG.md` stays hand-written per the core plan's
"Changelog and version display" and is never generated from commit messages. Commits that
change something a member notices against the last release (a fix for a bug a release shipped,
a new or changed behavior, a speed-up worth telling) add their line under `[Unreleased]` in
`CHANGELOG.md` itself, under the heading `plans/core/distribution.md` "Changelog and version
display" gives it (a corner-case fix under `### Minor fixes`, a small change that is no fix
under `### Other stuff`), in one or two lines. When the section has a bullet on the same subject,
the change goes into that one, and `just changelog` fails when the section is too long. Fixes for
something no release has shipped add none; neither do changes that reach only a PES version no
release has promised, nor changes to a tool no release has presented in its notes or the
`README.md`:
the release that first presents it describes it whole, in one bullet (0.1.0 will for the
Compiler and the Export upgrader), and `just changelog` fails on an entry for a tool on its
list of those not presented yet. There is one `fix` type for both:
`git log --grep '^fix(' -- CHANGELOG.md` lists the fixes a release note owes its readers. Do
not include agent co-authoring lines.

To commit:

1. If you changed something a page is drawn from, draw the page again and stage it with the change:
   `just roadmap` for the worklog, `just crate-map` for a `Cargo.toml`, and either one for its own
   script in `scripts/pages/`.
2. Write the message to a file and check it with `python scripts/gates/commit_message.py <file>`.
3. Commit with `git commit -F <file>`. Merge with `git merge --no-ff <branch> -F <file>`.

The development cycle this project is run with has a commit wrapper that does all of this in
one command, with the checks `bonsai.toml` lists, and commits nothing when one fails. Where the
cycle is attached (`AGENTS.md` "Who reads what"), nobody commits or merges another way, a lead,
a sidekick or a script alike.

`just commit-messages <base>`, part of `just gates-changed`, checks every commit since the last
gated one, so one that skipped the check fails there instead of reaching a push. What no script
can tell stays the writer's: that the summary says what changed, in the mood above.

## Toolchain notes

- The toolchain is pinned by the root `rust-toolchain.toml` (exact stable version plus the
  `wasm32-unknown-unknown` target); rustup picks it up on checkout. Bumping the version is its own
  commit: run the gates on the new toolchain, fix what the new clippy lints flag, then commit, and
  make the new version the VPS's rustup default (`RUNBOOK.md`, the VPS's tools). Never let a
  `rustup update` be the reason the gate is red.
- **Builds leave two logical processors free.** `.cargo/config.toml` sets `build.jobs = -2`
  (relative to the CPU count, so CI is capped the same way); rustc's codegen threads share that
  jobserver budget. Pass `--jobs N` to override for one run.
- **`cfg`-gated code is compiled on every CI OS.** Modules built `#[cfg(any(windows, test))]`
  exist on Linux only for their tests, so every item in them needs a portable test or the Linux
  gate fails with `dead_code` while the Windows gate, where the real caller exists, stays green.
- **PowerShell false failures with cargo.** cargo writes progress to stderr; redirecting (`2>&1`)
  or piping turns that into a `NativeCommandError` and a nonzero exit code on success. Judge by the
  output (`Finished`, `test result: ok`), or run the command bare and echo `$LASTEXITCODE` after.
- **Line endings are LF everywhere** (`.editorconfig`, `.gitattributes`, `.vscode/settings.json`
  all say so). The trap is Python on Windows: text-mode `open()` writes `\r\n` on save and append,
  silently converting a whole file and making every line show as changed. Scripts that touch repo
  files open them with `newline="\n"`, or read and write bytes; `Path.write_text` takes
  `newline="\n"` too (Python 3.10+), and its default converts. rustfmt emits LF by default.
  `just line-endings`, the gates' first, lists every tracked file whose working copy has other
  endings than `.gitattributes` asks; git normalizes a text file on commit, so only the working
  copy shows the leak, and the leak still breaks what reads it (`cargo fmt --check`, a hashed
  file such as `aatf`'s `logic.rhai`). Binary fixtures are exempt: `.gitattributes` marks
  `crates/**/tests/fixtures/**` as `-text`, so a game file that happens to contain CRLF is stored
  as is (normalizing one once shrank a `cpk` fixture by 97 bytes).
