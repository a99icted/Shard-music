# Shard proc-macro-error2 patch

Source: crates.io `proc-macro-error2` 2.0.1, upstream commit
`9b129234ed8f50d3ff8da09041dcbd980b63fc8c` from
https://github.com/GnomedDev/proc-macro-error-2.
Licensed under MIT OR Apache-2.0; both original licenses are included.

The published 2.0.1 release is pulled in by GPUI through
`stacksafe -> stacksafe-macro`. It declares `extern crate proc_macro` privately
but publicly re-exports it in `__export`. Rust reports E0365 as a future
incompatibility (https://github.com/rust-lang/rust/issues/127909).

The sole source change makes the existing declaration public, as recommended
by rustc. No diagnostics are suppressed. The rest of the published sources,
tests and manifest are preserved. Cargo selects this copy through the root
`[patch.crates-io]`; do not edit the user's Cargo registry cache.

Replace this patch with a published upstream release when it fixes the
re-export and passes Shard's build and lint checks.
