# Platform branches

`main` contains the Windows application: GPUI interface, Windows integrations,
Rust library services, SQLite schema, LAN protocol, tests, installer, and Windows
CI. Library tests with `--no-default-features` remain useful for testing services
without loading the desktop interface; this option does not imply a mobile app.

[`codex/android-app`](https://github.com/a99icted/Shard-music/tree/codex/android-app)
contains the mobile project, Kotlin / Compose UI, Media3 playback, Gradle wrapper,
native JNI crate, `src/mobile.rs` command boundary, mobile tests, build scripts,
and Android CI. Its `mobile/README.md` documents mobile builds. Cross-platform
design and mobile validation documents are also retained there.

On December 7, 2026, commit `c2d8f56` preserved the latest mobile sources and Rust
core from `main` at `b77be5d`, while retaining the Android branch's existing
history. The preservation commit removes 3,658 tracked generated files: Gradle
caches, app build output, and prebuilt JNI binaries. The 52 mobile source/build
definition files match the pre-split `main`; JNI binaries are built from source.
Android CI now targets `codex/android-app`.

The split removes mobile files from the current `main` tree without rewriting
published commits. Historical release notes still describe what their original
releases contained. Existing local `mobile/` files are retained on disk and
ignored by `main`; their presence is not part of the Windows source tree.

Keep platform-specific work in its respective branch. Transfer Rust service or
LAN protocol fixes deliberately, with their tests, so later merges do not
reintroduce the mobile project into `main`. The Windows SQLite schema and LAN
protocol are preserved by this split.

The previously built 0.1.13 installer remains an artifact of `b77be5d`. A new
Windows source build uses the split tree; this repository change does not modify
the existing installer in `dist/`.

Validation of the split Windows tree:

- `cargo clippy --locked --all-targets -- -D warnings`: passed.
- `cargo test --locked --offline --lib --bins --tests -- --test-threads=1`:
  183 passed, 14 ignored, no failures.
- `cargo test --locked --offline --no-default-features --lib -- --test-threads=1`:
  126 passed, 9 ignored, no failures.
- `cargo build --locked --offline --future-incompat-report`: passed; no future
  incompatibility warnings.
- All 52 mobile source/build files in the preservation commit were compared
  against the pre-split `main` and match. Both branch histories are ancestors of
  the preservation commit, and no generated mobile files remain tracked there.
- Local links in 27 documentation files were checked. The mobile APK was not
  rebuilt as part of this repository split.
