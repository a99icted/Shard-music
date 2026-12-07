# Shard 0.1.13 — Daily Mix, Discord Presence & Batch Editing

Shard 0.1.13 adds daily playlists built from your local listening habits, Discord activity with track artwork, and tools to clean up metadata across multiple tracks at once.

## Daily Mix

- Home now offers up to four system playlists named **Mix #1–#4**, covering recent favorites, all-time favorites, rediscovery, and recently added music.
- Mixes refresh once a day when Shard starts or Home reloads. Use the circular-arrow icon for an explicit refresh. Collapse the section by clicking its heading; the refresh icon hides with the cards.
- Selection uses listening history, favorites, artist affinity, and novelty. No machine learning, embeddings, audio analysis, or recommendation services are involved.
- Each mix targets 40 tracks. Artist limits prevent one performer from dominating. Smaller libraries receive fewer or shorter mixes, and mixes with fewer than five eligible tracks are not created.
- Ignored tracks and missing or empty audio files are excluded. Refreshing reuses system playlist IDs and does not accumulate old playlists or rewrite the active queue.
- Daily Mix playlists remain on their device and are excluded from LAN playlist transfer.

## Discord Rich Presence

- New **Settings → Integrations** category with an enable switch, editable **Discord Application ID**, and connection status. Integration is off by default.
- Share the current track, artist, and playback progress while Shard is open or minimized. Activity follows track changes and seeks, reconnects after Discord restarts, and clears on stop or exit.
- **Track artwork** replaces the app icon when a public cover URL is available from Spotify, YouTube, or Yandex Music. Search previews reuse their thumbnails. Images load in the background, and stale results are discarded when tracks change.
- Choose whether to show the title, artist, time, artwork, and **Listen to SHARD** button. Pause hides the card by default; an optional paused card shows a static position.
- The button opens a Spotify track or a Spotify search for other sources. Discord shows it to other users and hides it on your own profile.
- Requires the Discord desktop app with activity sharing enabled. No bot token, account token, or OAuth login is needed. Local-only artwork without a public URL keeps the application icon.

## Batch metadata editing

- Selected-track actions now include **Edit titles and artists…**.
- Set one shared artist for the selection, replace entire titles, or replace a literal fragment in every matching title. Leave the replacement empty to remove that fragment.
- Combine artist and title changes in one operation. For example, change the artist from `Farrys` to `найтивыход` and remove `найтивыход - ` from each title, turning `найтивыход - 68 собак` into `68 собак`.
- Preview affected tracks and the total change count before saving. Matching includes case, spaces, and punctuation; titles without a match stay unchanged.
- Changes commit as one SQLite transaction. Invalid results or a database failure roll back the entire selection. Audio files and embedded tags are not rewritten.
- **Ctrl+A** selects every track in the current playlist or filtered list, replacing selection from other lists. Input fields retain their normal text-selection shortcut.

## Compatibility and download

Your library, user playlists, favorites, ignored tracks, and listening history are preserved. The database upgrades to schema version 8 for Daily Mix metadata. Discord preferences are stored in the existing settings file.

Download **Shard-0.1.13-Setup-x64.exe** for **Windows 10 (2004+) / Windows 11 x64**. The installer bundles yt-dlp, FFmpeg, ffprobe, Node.js, the Visual C++ runtime, and dependency licenses. No separate Rust or media-tool installation is required, and installation does not require administrator rights.

The accompanying `.sha256` file contains the installer checksum. A payload manifest and verification report are provided as separate assets.

This is a Windows release. The Android app remains at version 0.1.8; Daily Mix service commands are available in the shared core, but no Compose interface or new APK is included.
