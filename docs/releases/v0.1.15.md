# Shard 0.1.15 — Track JSON Exchange & Download Improvements

Shard 0.1.15 adds portable track metadata exchange, exports public music collections directly from links, and improves artwork, download controls and error diagnostics on Windows.

## Track import and export

- Open **Settings → Storage → Import and export** to exchange track lists as JSON.
- **Local export:** save the entire library or several selected playlists. Shared tracks and detected duplicates are stored once, while each playlist keeps its name, membership and track order.
- Search playlists by name without losing selections hidden by the search. **Save selected** is above the list, and a floating **↑** button returns to the top.
- **Internet export:** switch to **Internet**, paste a public **Spotify, Yandex Music or YouTube** track, album or playlist link, and choose **Get track list**. Review the metadata, then save it as JSON without downloading audio or adding it to the local library. Requests can be cancelled; editing the link or closing the dialog discards stale results.
- Exported metadata includes track titles, artists, source links and duration. Local exports also preserve creation timestamps and favorite/ignored status. Audio files and machine-specific paths are not embedded.
- **Import:** drop a JSON file onto the dashed area or click it to choose a file. Shard detects its format, validates its contents and shows a review before offering **Download tracks**.
- Supported input structures include **Shard JSON v1**, Spotify account playlist/library exports and Web API playlist/saved-track responses, and YouTube / yt-dlp video or playlist JSON. Partial Spotify pages show a warning; only entries present in the file are imported.
- JSON imports automatically reuse existing tracks and repeated entries without duplicate prompts. Tracks are added to every destination playlist in the original order. Existing metadata and favorite/ignored choices are preserved; completed tracks remain available after cancellation.
- Track lists from all sources use one portable Shard export format. This is a metadata exchange file for Shard, not a native playlist-upload file for Spotify or YouTube. Local tracks without a source link remain in the export but cannot be downloaded from JSON.

## Artwork and download controls

- Spotify artwork takes priority for downloads, track discovery and Discord Rich Presence. Other sources use title/artist matching with duration and recording-version checks; the previous source remains when no match is found.
- **Settings → Storage → Refresh artwork** can replace old YouTube thumbnails with matching Spotify covers without downloading audio again.
- Download dialogs now offer an optional **Use cookies** switch. Read cookies from Google Chrome or choose a Netscape-format **cookies.txt** file. The choice is saved and captured when a download is queued, including audio matching for Spotify and Yandex Music links.
- Added an **Error log** accessible from Settings, Downloads and error notifications. It retains the latest 100 errors from the current session with UTC time, a short reason, expandable diagnostics, and actions to copy one entry or the complete log.
- Failed entries in partially downloaded collections are retained in the error log. Downloader diagnostics include the original failure and process exit code.

## Interface and bundled tools

- Fixed Webcore dialog frames and scrolling: content scrolls inside a bounded frame while its title bar stays in place. Errors and destructive actions use a clearer red color.
- Updated the download-tool packaging flow to refresh yt-dlp, FFmpeg and ffprobe with checksum verification and license notices. The installer includes **Node.js 24.23.0**.
- Updated network dependencies, including ureq, url and rustls, and resolved strict Clippy warnings in the desktop build.

## Download and compatibility

Download **Shard-0.1.15-Setup-x64.exe** for **Windows 10 (2004+) / Windows 11 x64**. The installer includes the optimized application, yt-dlp, FFmpeg, ffprobe, Node.js, the Visual C++ runtime and dependency licenses. No separate Rust or media-tool installation is required. Installation does not require administrator rights.

Updating preserves your music library, playlists, favorites, ignored tracks, listening history and preferences. This release does not change the database schema or LAN protocol. Android development remains in its separate branch.
