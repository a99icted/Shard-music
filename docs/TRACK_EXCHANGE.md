# Track metadata import and export

Open **Settings → Storage → Import and export**.

**Export to JSON → Local** offers the complete track library or a selection of
several playlists. **Save selected** is above the list. Search filters playlist
names without losing selections hidden by the filter. The floating **↑** button
returns the dialog to the top. Select playlist checkboxes, then **Save selected**. Shared tracks,
repeated source links and duplicates matching Shard's existing metadata rules
are stored once. Each playlist retains its name, track membership and order.
Exporting all tracks exports the library without playlist memberships.

**Export to JSON → Internet** accepts a public Spotify, Yandex Music or YouTube
track, album or playlist link. Choose **Get track list** (or press Enter in the
link field) to fetch metadata, review the collection name, track count and first
entries, then choose **Save JSON**. This produces the same portable Shard format
without downloading audio or adding tracks/playlists to the local library.
Source links, titles, artists, duration and track order are preserved; duplicates
are stored once. Unavailable YouTube entries without source links are retained
and counted in the review. Fetching supports Cancel; switching to Local, editing
the link or closing the dialog cancels the current request and discards stale
results. YouTube metadata uses the existing yt-dlp integration and cookie choice.

The import area is a rectangle with a dashed border. Drop a JSON file onto it
or click it to open the file picker. Dropping a file elsewhere in the app opens
the same import flow.

Shard reads and validates the entire file offline, detects its format, and
shows a review with the number of downloadable tracks, unavailable entries
and playlists. Reading the file never starts downloads. **Download tracks**
adds the reviewed contents to the existing download queue; Cancel discards
the review. Download progress, cookies, Stop and error history work as for
ordinary downloads. JSON imports always reuse duplicates automatically,
regardless of the ordinary download duplicate-warning preference. Existing
tracks retain their metadata and favorite/ignored status. Successfully imported
tracks are attached to every selected playlist, in its original order.

## Supported JSON structures

| Format | Recognized structures | Notes |
| --- | --- | --- |
| Shard v1 | `format: "shard"`, `version: 1`, `tracks`, `playlists` | Portable metadata for mixed YouTube, Spotify, Yandex Music and local tracks. |
| Spotify account export | `playlists[].items[].track` with `trackName`, `artistName`, `trackUri`; `tracks[]` from YourLibrary with `track`, `artist`, `uri` | Multiple account-export playlists are supported. Local Spotify tracks, episodes and unavailable items are counted and skipped. |
| Spotify Web API | Playlist `tracks.items[].track` or saved-track page `items[].track` with `name`, `artists`, `duration_ms`, `uri` / `external_urls.spotify` | A page with `next`, a positive `offset`, or a larger `total` shows a partial-list warning. Shard imports only records present in the file. |
| YouTube / yt-dlp | Playlist `entries[]` or one video object with `extractor` / `extractor_key` | Reads `track` / `title`, `artist` / `uploader` / `channel`, `webpage_url` or video ID, and duration in seconds. Deleted/private videos are counted and skipped. |

Shard writes one common format for all sources. This file is a Shard metadata
exchange file; it is not a native playlist-upload format for the Spotify or
YouTube applications. YouTube Takeout CSV files and Spotify listening-history
JSON have different structures and are not accepted by this JSON importer.
Yandex source links are supported in Shard JSON through the existing music
matcher; a separate Yandex account-export parser is not provided.

Spotify and Yandex audio uses the existing metadata-to-YouTube matching flow.
YouTube source links download directly. Tracks without source URLs remain in
the exported metadata but cannot be downloaded from a JSON file. The review
includes them in the unavailable count. Audio files, artwork binaries, database
IDs and machine-specific file paths are not embedded in the JSON.

## Shard v1 example

```json
{
  "format": "shard",
  "version": 1,
  "playlists": [
    { "name": "Morning", "tracks": [0, 1] },
    { "name": "Favorites selection", "tracks": [0] }
  ],
  "tracks": [
    {
      "title": "Song",
      "artist": "Artist",
      "source_url": "https://www.youtube.com/watch?v=abcdefghijk",
      "duration_ms": 180000,
      "created_at": "2026-12-08 10:20:30",
      "favorite": true,
      "ignored": false
    },
    {
      "title": "Local recording",
      "artist": "",
      "source_url": null,
      "duration_ms": 90000,
      "favorite": false,
      "ignored": false
    }
  ]
}
```

Playlist `tracks` arrays contain zero-based indices into the shared track array.
When a new track is downloaded, its exported title, artist, creation timestamp
and favorite/ignored state are restored. Audio duration comes from the downloaded
file. Existing duplicates are reused without overwriting their attributes.
Reused duplicates still appear in each destination playlist. Interrupted imports
keep completed tracks and restore the successfully resolved playlist members.

Validation checks the `.json` extension (case-insensitive), UTF-8 JSON syntax
(including optional BOM), format version, typed metadata, nonempty titles,
nonnegative duration, playlist index bounds and supported individual-track HTTPS
URLs. Playlist/album URLs cannot masquerade as individual track entries. Limits
are 32 MiB, 50,000 track entries, 1,000 playlists and 1,000,000 memberships.
Export replaces the destination only after the complete temporary file is
serialized, written and flushed.

## Verification

`tests/track_exchange.rs` covers format detection, metadata and membership
round trips, account/API Spotify exports, YouTube durations, unavailable entries,
paging warnings, invalid files and BOM/extension handling. Service tests cover
multiple playlists, export deduplication including local tracks, atomic export
failure, favorite/ignored restoration, automatic duplicate reuse, partial failure
and cancellation.

Run the isolated desktop review/layout check without network downloads:

```powershell
cargo run --locked --example layout_preview -- 960 640 --hidden --exchange-check
```

It checks file review/cancellation without downloads, playlist search retaining
hidden selections, invalid-link rejection, the scroll-to-top action,
invalid-file errors, and bounded import/local-export/Internet-export dialogs across five styles at
960×640, 640×360 and 340×240. It uses a temporary library.
