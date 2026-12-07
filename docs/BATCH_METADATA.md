# Batch track metadata

In a library or playlist, select tracks and open **Selected track actions → Edit titles and artists…**. `Ctrl+A` selects all tracks in the current list, preserving its order and replacing selections from other lists. When a search filter is active, it selects the matching tracks. Text inputs retain their normal `Ctrl+A` behavior. Modal dialogs, Home, settings and online search do not select library tracks through this shortcut.

Enable **Shared artist** to assign one artist to the selection. Titles offer **Keep unchanged**, **Replace entire title** (the same title for every selected track), and **Replace text**. Replacement matches all literal occurrences, including exact case, spaces and punctuation. Leave the replacement empty to remove the matching fragment. Tracks without a match keep their title. Artist and title changes can be applied together.

For example, set the shared artist to `найтивыход`, find `найтивыход - ` (including the final space), and leave the replacement empty. The track `найтивыход - 68 собак` by `Farrys` becomes `68 собак` by `найтивыход`.

The dialog previews up to five changed tracks and shows the total affected count. Empty resulting titles, empty shared artists, empty search literals and metadata fields over 500 characters are rejected. The entire selection commits in one SQLite transaction using current database values. A validation error, deleted track or SQL failure rolls back the whole operation. Only library title/artist fields change, following the existing single-track editor; audio files and embedded tags are not rewritten.

Validation:

- `cargo test --locked --no-default-features --lib services::metadata:: -- --test-threads=1`
- `cargo test --locked --bin shard ui::selection::tests:: -- --test-threads=1`
- `cargo run --locked --example layout_preview -- 960 640 --batch-metadata-check`

The preview check uses a temporary library, dispatches real `Ctrl+A` keystrokes to the playlist and an input field, exercises the form in both visual styles, saves metadata and verifies unselected tracks are unchanged.
