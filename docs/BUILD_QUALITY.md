# Build quality

The `Windows quality` workflow runs on pushes to `main` and pull requests.
It checks every desktop target with Clippy warnings treated as errors, runs
library, desktop and integration tests, checks the core without desktop
features, and builds the debug executable with a future-incompatibility report.
Media tests use the tools installed by `scripts/setup-youtube.ps1`. Tests that
need live YouTube or a physical audio device remain explicitly ignored.

Run the same checks locally:

```powershell
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --lib --bins --tests -- --test-threads=1
cargo test --locked --no-default-features --lib -- --test-threads=1
cargo build --locked --future-incompat-report
```

Run the dialog regression preview in an isolated temporary library:

```powershell
cargo run --locked --example layout_preview -- 960 640 --aero --hidden --dialog-check
```

It checks Import and expanded Error log dialogs in Webcore, Classic and
Glassmorphism at 960×640, 640×360 and 340×240: frame containment, vertical
scrolling to the footer, horizontal overflow, copying an actual error entry
through the system clipboard and retaining entries after notification dismissal.
Use `--aero --import` or `--aero --error-log` without `--hidden` for manual
inspection with generated errors. The preview does not use the user's library.

Run Cargo test suites sequentially. A test executable still running on Windows
can prevent the linker from replacing that executable in a later test run.

Use `--offline` after dependencies have been downloaded. The executable is
`target/debug/shard.exe`; release builds use `--release`.

## Rust compatibility fixes

- `vendor/gpui/src/taffy.rs` uses explicit `f32` grid literals instead of
  relying on the compiler's float fallback. See `vendor/gpui/SHARD-PATCH.md`.
- `vendor/proc-macro-error2` preserves crates.io version 2.0.1 with one source
  fix: `pub extern crate proc_macro`. The original private declaration was
  publicly re-exported, triggering future error E0365. It is used by
  `gpui -> stacksafe -> stacksafe-macro`. No fixed version was published when
  this patch was added. See its `SHARD-PATCH.md` for source and removal criteria.

Both patches are selected in `Cargo.toml` and recorded in `Cargo.lock`.
They do not require changes to the local Cargo cache. Old
`cargo report future-incompatibilities --id ...` reports can still describe
past builds; assess the output of the current build rather than a saved id.

## Warning cleanup

Nested conditions and fixed-size PCM sample iteration follow current Clippy
recommendations. Download batches and extracted audio metadata have named
types, keeping the internal interfaces readable. Regression tests cover the
existing duplicate-review, import, cancellation and audio behavior.

Update progress computes percentages with a wide intermediate, handles an
unknown total and clamps inconsistent counts to 100. The downloader currently
limits installers to 1 GiB, so overflow was not reachable through normal update
downloads; the helper now also handles arbitrary `u64` counts safely.

The full desktop test run also exposed an OBS startup failure: Windows had
reserved TCP port 17863 inside an excluded range. `ObsStream` now keeps that
preferred port when available and falls back to an OS-assigned loopback port
on `AddrInUse` or `PermissionDenied`. The settings display the actual URL;
an existing OBS source may need that URL updated when a fallback is required.
A regression test occupies the requested port and checks that the fallback
serves the WAV endpoint on a different loopback port.

Windows also inherits nonblocking mode from the OBS listener on accepted
sockets. The stream worker now explicitly selects blocking mode before
setting its read/write timeouts. Previously a temporary `WouldBlock` (10035)
could terminate an established WAV stream. A regression test passes a
nonblocking accepted socket and sends the HTTP request after a short delay.

Repository-wide Rustfmt normalization remains separate: existing files contain
formatting differences outside these changes. The workflow therefore enforces
Clippy and tests, without claiming that `cargo fmt --all -- --check` is clean.
