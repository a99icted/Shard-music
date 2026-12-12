# Shard 0.1.17 — Cookie Handling & Stability Fixes

Shard 0.1.17 improves cookie handling for downloads, reduces unnecessary SQLite write locks, and fixes two Windows build and release checks.

## Downloads and cookies

- Enabling **Use cookies** without a saved file now opens a picker for an exported **Netscape cookies.txt**, the same format used by spotDL's `--cookie-file` option.
- Cookie exports are checked before downloading. Empty files, malformed rows, JSON exports and browser SQLite databases receive a clear error explaining which file is needed.
- Each download client uses its own temporary cookie file. yt-dlp can update that copy without overwriting the original export or another download client's cookies. Temporary copies are removed when the client is released.
- **Chrome** remains available as an explicit source. Errors involving a missing, locked or Windows-encrypted browser cookie database now explain the source of the failure and suggest an exported cookies.txt. The original downloader diagnostics and exit code remain available in the error log.
- Direct Chrome extraction still depends on the browser profile and Windows encryption support. This update does not bypass those restrictions; use an exported cookies.txt when Chrome extraction is unavailable.

## Database stability

- Reopening a library with the current schema no longer reapplies the schema or writes initialization data. This avoids unnecessary contention with active downloads and playback statistics.
- Reading daily mixes that have already been generated for today no longer acquires the SQLite write lock during navigation or library refresh.
- Migrations reserve the writer before reading the schema version again, preventing stale read snapshots when several connections open an older library at the same time.
- Added regression tests that keep a write transaction active while reopening the library or reading cached daily mixes.

## Windows build and release fixes

- Windows quality checks explicitly pass the installed media tools directory to tests, so the GIF/video background test can find FFmpeg independently of temporary library and build locations.
- The updater smoke test now discovers Inno Setup in the same order as the packaging script: an explicit compiler path, an installed compiler on PATH, then the local build cache. A successful package build no longer fails the next check merely because it used an installed compiler.

## Download and compatibility

Download **Shard-0.1.17-Setup-x64.exe** for **Windows 10 (2004+) / Windows 11 x64**. The installer includes the optimized application, yt-dlp, FFmpeg, ffprobe, Node.js, the Visual C++ runtime and dependency licenses. No separate Rust or media-tool installation is required. Installation does not require administrator rights.

Updating preserves your music library, playlists, favorites, ignored tracks, listening history and preferences. This release keeps the current database schema and LAN protocol.
