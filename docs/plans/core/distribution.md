# Unlimited Tool Works: Core plan: Distribution and updates

> **Plan:** work not built yet (the open phase's sections may be partly built). What the suite does now is described in `docs/spec/`.

## Distribution and updates

### Distribution: portable .7z bundle

What exists of this is in `spec/core/distribution.md` "Distribution: portable .7z bundle".

There is no installer. Each release is a `.7z` archive containing:

- `UTW.exe` (or the `utw` Linux binary), the single self-contained binary
  (`development_plan.md` "The project's name: Unlimited Tool Works")
- `quick_compile.bat`, the double-click launcher: opens the GUI on
  the Compiler and starts a compile (see `architecture.md` "Launch modes" under Architecture).
  The Windows archive alone has it. The Linux one ships no launcher, not a `.sh` twin: a Linux
  member can be expected to work from a terminal, where the one command is typed as easily, and
  the bundle's readme gives it

  Its source is in `resources/bundle/`, checked out with CRLF line ends (`.gitattributes`), as cmd
  expects of a batch file
- the empty folders `exports/` and `old_exports/`, which the Compiler and the Export upgrader read
- a basic readme, `README.txt`, pointing into the app: the full help and the changelog live in
  the help window (see `gui.md` "Help window" under GUI Design), and `UTW help --export` produces
  the same text as files for the release page. It is a `.txt`, not a `.md`, because a
  double-click opens a `.txt` in Notepad on any Windows, where a `.md` opens whatever app
  claimed it, or asks
- a `licenses/` folder:
  - the project's `LICENSE-MIT` and `LICENSE-APACHE`;
  - the licenses of the two third-party works the suite bundles itself rather than through a
    crate, Roboto Flex's `RobotoFlex-OFL.txt` (`resources/fonts/`) and `PHOSPHOR-LICENSE.txt`
    (`resources/icons/`, for the icon font's outlines copied from Phosphor), copied as they
    are, because `cargo-about` sees crates alone and its notices would leave both out;
  - `THIRD-PARTY-NOTICES.txt`, the license notices of every crate the exe links and of egui's
    bundled fonts, whose licenses ask that their notices travel with every copy.

  The licenses go in a folder, not beside the exe, because members open the exe and the readme
  and nothing else, so the top folder keeps to those. The repository keeps its two license
  files at its root, where the convention and GitHub's license detection look.

  The notices are generated at each release from `cargo-about`'s JSON (installed on the
  release machine, not a crate the exe links), with the licenses it accepts read from
  `deny.toml`'s allowlist, so the two cannot drift. A hand-kept list would miss a dependency
  `Cargo.lock` gained. Each license appears once: its text, then every crate under it with the
  copyright lines its own copy states, which are what the licenses ask to keep (cargo-about's
  own listing repeats MIT once per copyright line, 117 times for 0.0.1). The workspace's crates
  are left out, because the two license files cover them. `THIRD-PARTY-NOTICES.txt` is about
  70 KB, 18 KB of the archive.

`just release <version>` (`scripts/release/release.py`), run on Windows, builds the exe with
`--locked` and stages those files under one top folder, `unlimited-tool-works-<version>/`, so
"Extract here" makes one folder rather than scattering the files. It packs that folder with
7-Zip as `unlimited-tool-works-<version>-windows.7z` in the `dist/` folder of cargo's target
directory (asked of `cargo metadata`, because a developer may have moved it). Beside the
archive goes its checksum, `<archive>.sha256`, in `sha256sum`'s format
(`<hex>  <archive name>`), which `sha256sum -c` and PowerShell's `Get-FileHash` both check.

The recipe refuses:

- a dirty tree;
- a version other than the workspace's;
- an archive that already exists (a release is never overwritten);
- a readme whose first line names another version.

It ends by listing the archive and comparing the listing with the staged files, so a 7-Zip that
skipped the empty folders fails the recipe.

It takes the executable's name from the built exe's own `--help` usage line and checks that
`quick_compile.bat` calls it. So the executable's name lives in the code's
constant, and the recipe cannot drift from it. The package name `unlimited-tool-works` is the
recipe's own constant, because no built file states it.

Beside the archive it keeps the release's symbols, never in the bundle: the built exe and its
`.pdb`, packed as `unlimited-tool-works-<version>-symbols.7z`. `scripts/release/symbolize_log.py`
reads that archive to name a posted `utw.log`'s backtrace (`architecture.md` "Diagnostic
logging"). The release profile builds with `debug = "line-tables-only"`, so the kept `.pdb`
names each frame's file and line as well as its function. The line tables live in the `.pdb`,
which leaves the exe's size as it was.

The exe carries no path of the machine that built it. A panic's location names its source
file, so a plain release build held the builder's home folder in about 2,300 strings (every
dependency under the cargo registry, the standard library under rustup) and the repository's
absolute path in one more (a build script's generated file).

The recipe builds with rustc's `--remap-path-prefix`, in this order, because the last prefix
that matches wins (measured on rustc 1.98.1):

1. the home folder becomes `~`;
2. `CARGO_HOME` and `RUSTUP_HOME`, when set, become `~cargo` and `~rustup`;
3. the repository becomes `.`;
4. cargo's target directory, when outside the repository, becomes `target`.

The flags go to cargo through `--config` on `target.x86_64-pc-windows-msvc.rustflags`, which
joins the array `.cargo/config.toml` sets there. `RUSTFLAGS` or `CARGO_ENCODED_RUSTFLAGS`
would replace that array, and with it `+crt-static`, leaving an exe that needs the VC++
redistributable (`spec/core/distribution.md` "Platform floor"). After the build the recipe
refuses an exe holding any of those prefixes, or naming `VCRUNTIME140.dll`. Cargo's own
`trim-paths` profile setting does the same with no paths to name, but it is unstable in cargo
1.98.

The `.pdb` keeps its paths (the linker's command line, the object files'), because it stays
with the maintainer. Its source paths are remapped like the exe's, which `symbolize_log.py`
prints as they are.

**Linux's bundle** holds the same files with `utw` for `UTW.exe` (the name its `--help` usage
line prints), packed as `unlimited-tool-works-<version>-linux.tar.gz`, not a `.7z`. A tar
keeps the binary's executable bit, which `.7z` extraction tools often drop, and a Linux member
unpacks a `.tar.gz` with what the system already has.

`release.py` packs it on Linux with Python's `tarfile`: the binary `0755`, every other file
`0644`, each entry owned by uid and gid 0 with no user or group name, so the archive names
nobody. It lists the archive back and compares the listing with the staged set, as the `.7z`
path does.

Its notices come from the Linux binary's own dependency graph (`cargo-about` run for
`x86_64-unknown-linux-gnu`), because the two platforms link different crates. The remap flags
go on `target.x86_64-unknown-linux-gnu.rustflags`, and the static C runtime check is Windows'
alone (a Linux binary links the system's glibc).

The built binary is 269 MB, 207 of it debug info, because `line-tables-only` still links in the
standard library's full debug info, which a Windows exe leaves in its `.pdb` (measured on the
first dry run's binary). So the recipe moves the debug info out as Windows' symbols are:

1. `objcopy --only-keep-debug` writes `utw.debug`;
2. `objcopy --strip-debug --add-gnu-debuglink=utw.debug` strips the shipped binary and names
   `utw.debug` in it, keeping the symbol table;
3. `utw.debug` is packed as `unlimited-tool-works-<version>-linux-symbols.tar.gz`, never in the
   bundle.

A crash's backtrace then names its functions but not its lines, which `utw.debug` gives
(`addr2line`). The binary drops to 60 MB, the bundle from 66.6 MB to 21.9 MB. Stripping the
symbols too saves 1.7 MB more and loses the names, and `.tar.xz` would pack 15.4 MB but needs
an xz decoder in the updater.

The readme is the one file, with a Linux line beside its `UTW.exe`. The binary is built on
Ubuntu 22.04 (glibc 2.35), the oldest GitHub runner image, so it runs on that release and any
newer distribution.

### Release builds in CI

What exists of this is in `spec/core/distribution.md` "Release builds in CI".

Update now is tested end to end (ST-UPD-04) against releases no member's check reads.

### Data location: asked on first run

What exists of this is in `spec/core/distribution.md` "Data location: asked on first run".

Some users want a fully portable install, others want their data to survive replacing or moving the
program folder. Following EGG-Translator's first-start wizard, the first run asks where to store
settings and data, with two options (each with a one-line hint, like EGG's buttons).

On a first run the GUI shows the dialog and writes the settings file to the chosen location.
The file's existence is what makes the choice stick. The dialog has no Cancel, because the
choice is needed to start.

A location that cannot be written (a program folder unpacked under `Program Files`, picked as
"Next to the program") keeps the dialog open with the error under the buttons, so the member
picks the other. It stays open because a choice that never reached the disk would be asked
again at every start, and the session's settings would vanish with it.

The portable file shadowing a config-dir choice, which EGG renames to `.bak`, cannot happen
here: the dialog shows only when neither file exists, and the program offers no later move of
the data location (moving the folder is the move).

**The settings file is written whole, commented.** The binary embeds `resources/settings.toml`,
every setting at its default, a comment above each saying what it does and which values it takes.
A settings file written fresh (the first-run dialog's choice, or a file that does not parse)
starts from that text, its values replaced by the session's. A save edits the file in place, so the
comments survive every later save.

A release ships no settings file. A shipped one would hide the first-run dialog, and impose the PES
version a release was made for on a member who plays another cup. The command line, which writes no
settings file, compiles on the built-in defaults until the window's first start.

The comments are written for members, not taken from the code's doc comments, which speak to
developers. A test of the `studio` crate keeps the file's keys and values equal to the registered
tools' defaults.

**The first run also picks the PES version.** The dialog has a PES version box, set to the version
whose savefile was changed last, which is most often the one the current event is played on. With no
savefile found, it is the newest PES whose exe is in the default PES folder, and with none of those
either, the default (PES 19). The member can change it.

The box stands above the location's two buttons, since pressing either one closes the dialog. It
lists every version and not only those found, so a member who installs PES afterwards can pick it.

The PES folder is not searched for: the default one follows the version (`20**`), so it already fits
a PES installed in its usual place. Steam's library folders are not probed either: a Steam install
is not the cup's (its launch is incompatible with the mods, `plans/team_compiler/gui.md` "Toolbar").

`studio` searches once, when the window starts with no settings file, and puts the version in the
session's settings. `studio_core`, which draws the dialog, then needs no savefile code.

One more thing is not data-dir cargo:

- The `old/` rollback binary is tied to the program folder, not the data.

The question is desktop-only: the browser build has no exe directory and persists to browser
storage.

### Self-update: in-place binary swap

Red updates by downloading the new release's 7z, extracting it as a **sibling folder**, and
migrating user data into it (settings via a transfer table, `teams_list.txt` via an interactive
diff, `exports/` contents, state files). Red needs this because its install folder is a pile of
engine files that must be replaced wholesale, with user data interleaved. Unlimited Tool Works'
folder is a few files, so the update inverts: **the folder stays, the binary is swapped in
place**, and there is almost nothing to migrate.

The desktop flow is coordinated by `studio` (the binary crate). `studio_core::updater` provides
generic release checking, download/verification, and binary replacement. `studio` separately
calls `teams_list`'s parse/reconcile logic for teams-list reconciliation. Core knows neither
teams-list/team-ID semantics nor team-format types. No plugin hook or new updater framework is
needed. This is desktop-only (`#[cfg(not(target_arch = "wasm32"))]`); the browser build updates
server-side.

0.0.1 ships steps 1 and 2, in the window only, its dialog without **Update now** (a disabled
one reads as an update that is not there), so a 0.0.1 member downloads 0.0.2 from the release
page, once. 0.0.2 adds steps 3, 4 and 6 (ST-UPD-03, ST-UPD-04) and the command line's notice.
Step 5 and the `update` subcommand come with the Compiler.

The HTTP client is `ureq` pinned to `=3.5.0`, with default features off, `rustls-no-provider`
and `platform-verifier`, `rustls` on `ring` handed to it as the crypto provider, the system's
certificate store, no gzip and a `User-Agent`. The pin is exact because `rustls-no-provider`
may change in a minor release.

`ring` compiles C and assembly, and stays, as an exception to "the shipped build is pure Rust
by default" (`CONTRIBUTING.md` "Dependencies"): the update path downloads and runs a new
executable, and a TLS fault in a released version strands its members, since the fix cannot
reach them by update. No replacement measured on 2026-11-12 is fit for that. `rustls-rustcrypto`
exists only as a pre-release whose readme says not to use it in production. `rustls-graviola`
compiles no C, but needs AVX2 and ADX among other processor features ("most x86_64 CPUs made
since around ~2014", its readme) and, read from its code, panics on a processor without
them; its readme calls the project very new. The system's TLS through `ureq`'s
`native-tls` is SChannel on Windows, with no compiled C and an exe 1.4 MB smaller, but
OpenSSL on Linux, linked from the system, so the Linux bundle would depend on the
distribution's library, and the two platforms would run two TLS stacks. The exception is
looked at again when a pure-Rust provider has a stable release and runs on every x86-64
processor.

1. **Check** (on a plain background thread): if `check_for_updates` is on, the window checks
   when it starts and every 5 minutes while it stays open, and a command-line run checks once
   as it starts (below). A check reads the repository's list of GitHub releases and takes the
   highest `v<version>` tag by semver, pre-releases included (the `v` is the updater's
   `TAG_PREFIX`, which a side line changes: RUNBOOK "Releasing a side line"), then compares it
   with the built-in `CARGO_PKG_VERSION`.

   No interval holds a check off across starts. Red spaced its checks out because a check
   slowed the compile's start; here every check runs beside the work and nothing waits for
   it. An interval across starts also broke the command line's notice: a window closed after
   its check and opened again within the interval had no offer to click, though the notice
   had just said to click it. Five minutes while the window is open shows a new release soon
   after it is out, and costs a window open all day 12 of the 60 requests an hour GitHub
   allows one address without a token. The period is fixed, not a setting: nobody would
   change it.

   Pre-releases are included: `releases/latest` skips a release marked Pre-release, which a
   0.0.x may be. A tag that is not `v` and a semver is passed over. The release's
   `body` (its notes) comes in the same response.

   A check stores nothing. A failed one (offline, rate-limited, a body that does not parse)
   shows nothing and writes one line to the log; the window's next check is 5 minutes later.
2. **Offer**: a newer version that isn't `skipped_version` becomes the status bar's
   `update_available` condition, `Update available: v<version>` in the link blue, its text and
   its **Details** button both opening the dialog. Nothing opens by itself.

   The dialog says "Unlimited Tool Works v<new> is out. You have v<own>." and shows the notes as
   Markdown in a scrolling box (`egui_commonmark`, as the help window). It offers:
   - **Update now**;
   - **Open release page**;
   - **Skip this version**, which stores `skipped_version` and drops the condition;
   - **Remind me later**, which closes the dialog; the next check offers it again.

   Turning checks off is the settings' `check_for_updates`, kept out of the dialog (Red's
   `fuckoff`). A `UTW update` subcommand that checks and applies non-interactively comes later.

   **The command line's notice.** A tool command (`UTW <tool> <command>`) looks for a newer release
   too, when `check_for_updates` is on: a member who only runs commands in a terminal never
   sees the status bar.

   - The check starts on a thread of its own as the command starts, and the command never
     waits for it. A compile or an upgrade outlasts the fetch; a quick `check` may not, and
     then prints nothing.
   - When the command ends, a reply that has arrived and offers a release (newer than the
     program's own version and not `skipped_version`) prints one line on stderr, after every
     other line of the run: `Unlimited Tool Works v<new> is out (you have v<own>). Start the
     program and click Update available to get it.` The line goes to the run's log file too
     (`architecture.md` "A run's log file").
   - No reply yet, a failed check and a release that is not newer print nothing. A failed
     check writes one debug log line.
   - The check stores nothing: the command line writes no settings.
   - `UTW help` and a command line refused before its tool runs check nothing. The exit code
     is the tool's, whatever the check did.
3. **Download + verify**:
   1. fetch the release's archive for the running platform (the Windows `.7z`, the Linux
      `.tar.gz`: the artifacts members download by hand, one serving both paths) into a temp
      folder on the executable's volume, with a progress dialog (`Downloading v<new>…
      <done> of <total> MB`, a bar, Cancel);
   2. verify its SHA-256 against the release's `SHA256SUMS.txt` asset (CI writes it);
   3. extract it (`sevenz-rust2` for the `.7z`; `flate2` and the `tar` crate for the `.tar.gz`).

   Any failure (the network, the checksum, the archive, a folder that cannot be written to)
   changes nothing. It shows `Update failed` with the reason (the updater's own sentence for
   it), then "Nothing was changed. You can download v<new> from the release page instead.", and
   **Retry**, **Open release page** and **Close**. Cancel is no failure: it returns to the
   offer, also when the request or the read it was clicked over then fails (a stalled
   connection is when a member cancels, and its timeout is not a failure to show them).

   While the download runs the dialog stays: the backdrop and Escape do nothing, because a
   stray click must neither cancel a download nor hide one that is running. A window closed
   then cancels the download and waits for the updater's thread, so a swap is never cut midway.

   The download **streams** the response body (`ureq`'s `into_reader()`) into the temp file,
   hashing and counting bytes as it goes. That is where the dialog's progress comes from. It
   also sidesteps `ureq`'s 10 MB default in-memory body limit, which the convenience readers
   (`read_to_vec`/`read_to_string`/`read_json`) enforce and a release asset exceeds
   (`into_reader()` is unbounded; `into_with_config().limit()` sets the limit of either kind of
   reader). Both HTTP calls run on a plain background thread.
4. **Swap**: first stage and verify the new bundle on the executable's volume. Move the running
   binary into `old/`, then put the new binary in place, and every other file of the bundle
   but `data/` (the readme, the licenses, the launcher) over the old ones.
   If replacement fails, restore the original.

   This is a recoverable sequence, not one atomic swap. When putting the old files back fails
   too:
   - the files set aside stay in `.update/backup` inside the program's folder;
   - the failure names that folder (and does not say nothing was changed);
   - no later update starts until the member has put them back or removed the folder.

   That refusal is for this case alone. The folder counts only while it holds a file: the
   empty folders left once the member has moved the files back refuse nothing. And an update
   that succeeded leaves a mark in `.update` before it deletes the folder, so a backup it
   could not delete (a file still held by an antivirus, or by another window running the
   program set aside) is known for leftovers: the next update clears it, or fails as on a
   folder it cannot write. The mark is written on success, not on failure, because a mark
   that could not be written must err toward refusing: the other way round, the next
   update would delete the only copies of the old files.

   A folder that isn't writable (e.g. Program Files) is found before the download starts and is
   a failure like the others, the release page its way out. There is no elevated relaunch,
   because the bundle is a folder the member unpacks wherever they can write.

   Two windows may run from one folder, and an update in one replaces the program under the
   other. That other window still runs the previous version and still offers the release, and
   its Update now would swap a second time: the new program moved into `old/` in place of the
   previous one, the way back lost. So a window notes its program file's size and date when it
   starts, and Update now is refused when the file in the folder is no longer that one: before
   the download, and once more before the swap, because the other window's update can end
   while this one downloads. It is a failure like the others, its sentence "The program was already
   replaced while this window was open, most likely by an update from another window. Close
   this window and start the program again to use the new version."

   Cancel is read once more when the download has ended, before the swap starts; a swap that
   has started runs whole.

   Restart only after active work is stopped and unsaved edits are handled by the ordinary
   close prompts.
5. **Teams list reconciliation** (on the first start of the new binary, not during the swap): the
   new binary carries the new upstream list embedded. The working `data/teams_list.txt` may
   contain user-added ID assignments (the grid's inline ID-cell writes; see the [Compiler
   plan](../team_compiler/README.md)), so it can't just be overwritten.

   The `studio` coordinator calls `teams_list`'s reconciliation, not the generic core updater,
   to **merge** instead of showing Red's pick-one diff:
   - rows only in the embedded list are added;
   - rows only in the working list (user additions) are kept;
   - conflicting rows (same team, different ID) take the embedded list's value.

   The result is presented as a reviewable summary (added / kept / overridden) before being
   written. Validate uniqueness of both team names and IDs before publication, because a new
   team's ID may collide with a retained local team's ID even when their keys differ. A change
   behind an unresolved conflict is dropped and reported for review, the rest applied (the
   noninteractive CLI does not guess).

   An unwritable data directory skips the merge with `teams_list_read_only`. The embedded list
   is not used in place of the working one, so the user's assignments keep winning until they
   move the install.

   The readme and `quick_compile.bat` are overwritten without ceremony (not user-edited).
6. **Restart**: `Update ready` says "v<new> is installed. The version you are running was
   moved to a folder named old, beside it." It offers **Restart now** (the ordinary close
   prompts, then the new exe starts and shows `Updated to v<new>` with What's new) and **Later**
   (the next start runs the new exe).

   Once the update is installed the status bar's offer reads `Update ready: v<new>`, its
   tooltip "<app> v<new> is installed. Restart to start using it.", and its text and Details
   open `Update ready` again. No check runs for the rest of the session, and Update now is not
   offered twice, because a second one would move the new program into `old/`, over the version
   to roll back to.

   Restart now asks the window to close as its close button does. When the close goes through,
   the program at the bundle's own path, now the new one, is started, once the closing
   program has released its instance lock and closed its log: started any earlier, the new
   window finds the lock held and opens as a second instance, with the second instance's
   log. A close that a tool's prompt holds drops the restart.

   A start whose version is newer than the one that last ran shows `Updated to v<new>`. The
   version that last ran is `last_run_version`, state the shell writes as it does `last_tool`;
   it is absent on a fresh install and after 0.0.1, which then show no notice.

   The settings file needs no transfer: it stays where it is, and the existing merge of
   `default_settings()` for missing keys (see `spec/core/gui.md` "Settings menu") absorbs
   new-version settings changes, which is what retired Red's transfer-table mechanism.
   While the version is 0.x, a key the program no longer reads gets no handling at all: it
   stays in the file as written, neither removed nor refused.

### Rollback

`old/UTW.exe` is kept (one version deep: each update replaces it). This covers the "new
version is broken" case that Red handles by preserving the entire old folder: the member
closes the program and copies the program file from `old/` over the one in the bundle's
folder. The launcher is not kept: 0.0.2 refuses the `--gui` that a newer `quick_compile.bat`
passes, so the help says to take the old launcher from that version's download.

The help's Updates topic gives those steps by hand. We do not add a settings menu button
that does the swap and restarts: it would need a confirmation, a version file kept in
`old/` to name what it goes back to, a state for a restart a tool's close prompt cancels,
and it would bring back the program alone, while the launcher and the readme stay the
newer version's.

### Changelog and version display

**One changelog, three readers.** `CHANGELOG.md` at the repository root, in the Keep a Changelog
shape: `## [Unreleased]` on top, then one `## [1.4.0] - 2026-10-02` section per release, with
two blank lines between one version's section and the next (`just changelog` checks them), so a
reader scrolling the file sees where each version starts. Lines are at most 95 characters long,
and no `code span` is split over two of them. Each bullet opens with its tool (`**The Compiler**: …`,
`**Save editor**: …`, `**General**: …` for what every tool shares), because that is how a
member reads it even though the version axis is one.

Inside a section the bullets stand under up to six headings, in this order, sorted by how much
a member needs them (Red's changelog does the same, and members read a long list only as far
as its first heading):

- `### Important`: what changes how a member works or what they must know (a new tool, a
  control that moved). This includes a file or setting an earlier release wrote that this
  one no longer reads, with what the member does about it ("Team files written by 0.0.1 are
  refused: export the team again, or rename `number` to `shirt_number` in the file"). Before
  1.0.0 nothing keeps such a file working, so this line is all the notice a member gets. A
  change that only does what members already expect is not Important, however much code it
  took, and goes under Other stuff: the Save editor listing only the cup's teams is what a
  member assumes it does, since most official saves hold no real teams;
- `### Useful`: what else was added or changed;
- `### New checks`: new warnings and errors (Live AATF, `check-aatf`, the compiler's checks),
  which a cup manager looks for in particular;
- `### Fixes`: bugs a member could hit using what a release promised, and every crash, loss of
  data or wrong file written however rare its case, because the member it reached needs to
  find it;
- `### Minor fixes`: corner cases few members ever reach (a popover left open while a page key
  moves the selection elsewhere) and cosmetic ones;
- `### Other stuff`: small changes that are not fixes (a wording, a colour, a hint), Red's own
  last heading, so `### Useful` keeps what a member would act on. A spacing or size tweak gets
  no line: nobody notices it, and nobody works differently for it.

**The whole section is short enough to be read in a few minutes.** Members and contributors read
nothing longer, however clear it is. So `[Unreleased]` holds at most 60 lines, which
`just changelog` checks, and while development is this fast its bullets are grouped and summed up as
far as they go:

- changes to one screen or one task share a bullet, and small fixes share one line that names their
  areas. The commits keep the details;
- a new change goes into the bullet that is there for its subject, before it gets one of its own;
- headings with nothing under them are left out.

A bullet says what changed and where, in one or two lines. How to do something is for the help and
the guides. A bullet explains it only when members must know it and it takes no more than a line or
two. Each bullet says it is a change: "added" for something new, "now" for a changed behavior, "no
longer" for one gone, since in the plain present it reads as what the tool always did. A fix names
its cause only where members need it, and a change that breaks a member's habit says why it was
needed. A bullet leaves out:

- what every change of its kind does anyway (both themes, a help topic);
- what follows from a sentence already there ("a line left in `settings.toml` does nothing"
  after "the setting is gone");
- a detail a member meets the first time they try the feature;
- praise ("so it is easier to see").

Each "new" or "now" is checked against the last release, not against the commits: a commit
that reworked a look may have kept the part a bullet would call new. A PES version no release
has promised (0.0.1 promised the Save editor on PES 2017) gets no entry, a fix or a file
refused alike: no member met it. Every reader below shows the `###` headings
as written, so the help window's renderer handles them.

The changelog is written in the step that changes the behavior, like the help topic (see
`spec/core/gui.md` "Help window"), from the first release on. An entry goes under
`[Unreleased]` in the commit that changes something a member notices against the last release:

- a fix for a bug a release shipped;
- a new or changed behavior;
- a speed-up worth telling.

The cut renames `## [Unreleased]` to the release's own heading, and the first entry after it
adds `## [Unreleased]` again. An empty one is not kept at the cut: the release's What's new
chapter would open with a heading over nothing.

A fix for something no release has shipped gets none, so the file itself tells the two kinds of
fix apart and commit types do not have to.

A tool no release has presented (named in its notes or in the `README.md`) gets no entry either,
even when its code ships in the bundle. The Compiler and the Export upgrader were in
0.0.1's binary but in neither, so no member uses them yet, and a list of changes to a tool
nobody has been told about reads as noise. The release that first presents a tool describes it
whole, in one bullet, as 0.0.1 did the Save editor. 0.0.2 named the two, but as previews that
nobody has used, and 0.0.3 hides their windows. So they count as not presented until 0.1.0 shows
them, and their changes get no entries before that.

Nothing else describes releases; the three places a user meets release notes all read this
file:

1. **The help window's "What's new" chapter**: the file embedded at build time, newest first,
   without its title line: the chapter's one topic is titled "Changelog" already, and the
   window would draw the same heading twice.
2. **The GitHub release body**: the release process copies the released version's section
   verbatim into the release notes. The updater dialog shows that body inline (see "Distribution
   and updates" step 2), so the dialog, the release page and the in-app chapter are the same text
   by construction rather than by discipline.
3. **The post-update notice**: `Updated to v1.4.0 · [What's new]` in the status bar on the first
   start of a new version, opening reader 1 (see `spec/core/gui.md` "Status bar").

**One version string, shown in one place.** `v{CARGO_PKG_VERSION}`, then the release stage
while there is one:

- ` pre-alpha` for 0.0.x (the previews: a few tools, for one cup's members);
- ` alpha` from 0.1.0 (the test releases for a restricted group of testers);
- nothing from 1.0.0.

Then comes ` (debug)` when `cfg!(debug_assertions)`, enough to tell a local build from a
release, which is the only distinction that has ever mattered in a bug report.

The stage is derived from the version's major and minor numbers in one function, not written
beside it, so a version bump can never leave a stale word. The semver itself carries no
pre-release suffix (`0.0.1`, not `0.0.1-pre-alpha`), because a suffix would change the release
tags and the updater's version comparison for a label. A beta stage, if the maintainer opens
one, is a ruling added here.

No git hash: it would need a `build.rs` or `vergen` for information the tag already carries,
since releases are built from tags.

Where the version string appears:

- **Status bar empty state**: the one always-visible place, and the line to paste into a report.
- **About** (logo click): the detailed block with Copy (see `gui.md` "Sidebar" item 1).
- **`UTW --version`**: the same one-liner on stdout (CLI equivalence); built,
  `spec/core/distribution.md` "Versioning: one workspace version, one exception".
- **Not the title bar**: the title is what the taskbar and alt-tab show, the surface for what
  the Studio is *doing* while the window is not in front (see `gui.md` "Window title"), and it
  is outside every screenshot a user crops to the window content.
- **Not beside the logo**: duplicate of the status bar, and homeless on the icon rail, which is
  all of the sidebar most of the time.

---
