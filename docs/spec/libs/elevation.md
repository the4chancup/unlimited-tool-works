# Unlimited Tool Works: Library crates spec: elevation

Part of the [Library crates spec](README.md).

## `libs/elevation`

Admin rights for the tools that need them, in one small platform crate. Compiling
into the PES install directory (the compilers' normal output target) fails on default Windows
installs when PES lives under `Program Files`, so all compiler tools that write to the PES
install directory need an elevation path.

- **Detect + relaunch**: `is_elevated()` plus an elevated relaunch of the current
  command line (`ShellExecuteExW` with `runas`, i.e. the UAC consent prompt), Red's
  `admin_tools.py` replacement. The relaunch re-attaches to the same workspace state via
  ordinary startup (settings file, CLI args preserved).
- **Start another program elevated**: the same call starts a PES exe set to "Run as
  administrator", which Windows refuses to start plainly (`spec/team_compiler/pipeline.md`
  "6. Post-processing").
- **CLI behavior**: an access-denied output path fails cleanly (a clear error and
  a non-zero exit) instead of half-written CPKs.

POSIX builds get an euid check in place of UAC. Consumers: `team_compiler` and `studio_core`.

The crate's whole surface:

```rust
/// Whether this process already has administrator (Windows) or root (POSIX) rights; `false` on
/// `wasm32`, where the question has no meaning.
pub fn is_elevated() -> bool;
/// Starts `program` with `args` elevated (the UAC consent prompt on Windows) in `folder`, its
/// working folder (`None` leaves the choice to the shell), and returns once the new process is
/// launched. On POSIX and `wasm32` this is `Unsupported`: the tool prints the sudo hint itself,
/// since it knows its own command line.
pub fn relaunch_elevated(
    program: &Path,
    args: &[OsString],
    folder: Option<&Path>,
) -> Result<(), ElevationError>;
/// Whether an I/O error is the access-denied kind that elevation would cure.
pub fn is_access_denied(error: &std::io::Error) -> bool;

pub enum ElevationError {
    Unsupported,       // this platform has no elevation prompt
    Declined,          // the user dismissed the UAC prompt (ERROR_CANCELLED)
    Failed(String),    // the OS call's message
}
```

- Windows: `is_elevated` reads the process token's `TokenElevation`; `relaunch_elevated` is
  `ShellExecuteExW` with the `runas` verb and `SEE_MASK_NOCLOSEPROCESS`, the arguments quoted
  for `CommandLineToArgvW` (a `"` inside an argument doubles the preceding backslashes and
  escapes the quote).
- POSIX: `geteuid() == 0` through `libc`.

The `unsafe` blocks (token query, shell execute, `geteuid`) each carry their `// SAFETY:`
comment, as the coding rules require for this crate. The `requireAdministrator` manifest feature
belongs to the `studio` binary (Phase 8), not here.

Tests can only cover what runs without a prompt:

- `is_elevated` agrees with the OS's own answer (`IsUserAnAdmin` on Windows, `getuid` on POSIX);
- `is_access_denied` on a `PermissionDenied` error and on another kind;
- the argument quoting on the known awkward cases (spaces, embedded quotes, trailing
  backslashes, an empty argument) checked against what `CommandLineToArgvW` gives back.

---
