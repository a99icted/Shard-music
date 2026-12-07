# Shard 0.1.12 — Listening Statistics, Year in Review & Cleaner Settings

Shard 0.1.12 adds a detailed view of your listening history, annual music recaps, and a more compact Windows interface.

## Listening statistics

- **A compact Home widget** keeps Today / Month / Year totals, a thin seven-day activity chart with exact-time hover tooltips, a collapse button, and a **Details →** link to the full dashboard.
- **Settings → Statistics** shows listening time for today, the last seven days, this month, this year, and all time. Switch top tracks and artists between Month, Year, and All time.
- **History across years** stays saved between launches. Compare annual activity and select a year to view its monthly chart and yearly rankings.
- **Collection control:** turn off new statistics with a toggle while continuing playback and keeping your saved history. Pauses and seek jumps remain excluded from listening time.

## Your year in music

- Open **Year in review** for annual listening time, unique tracks and artists, Top 5 tracks and artists, and your busiest day and month. Past years remain available throughout the year.
- From **December 30 through January 7**, a festive banner invites you to open the ending year's recap. In January, it opens the previous year's review.
- After the first viewing, the banner is replaced by a small festive shortcut below Settings until January 7. Viewing is remembered across restarts, separately for each year.
- Warm glowing lights, SVG evergreen branches, and a subtle winter gradient decorate the recap without covering its content.

## A cleaner interface

- Settings categories now use a grouped left sidebar. Customization has text tabs and a compact Classic / Glassmorphism style switch.
- Audio output uses a dropdown with a refresh button beside it. Local playback, the OBS stream, and update notifications use toggle switches.
- Storage paths and action buttons share compact rows. Track checks, missing-artwork updates, storage cleanup, and update checks keep their existing behavior.
- Track and playlist actions open as compact context menus beside the button or pointer. Right-click tracks to open the menu. Menus respect the window edges, scroll when needed, and close on an outside click, Escape, or selection. Forms and confirmations remain in dialogs.

## Reliability

- Detailed listening records preserve track titles and artists after tracks are removed from the library.
- The OBS stream falls back to an available loopback port when its preferred port is busy or reserved by Windows. Copy the actual URL from Audio settings into OBS.
- Fixed OBS request handling on Windows when accepted sockets inherit nonblocking mode.
- Updated Rust compatibility patches and added a Windows quality workflow with strict Clippy checks and regression tests.

## Existing listening history

Your music, playlists, settings, daily listening totals, and previous all-time ranking are preserved. Older track sessions did not contain dates, so their monthly/yearly rankings and unique-track/artist counts cannot be reconstructed. Earlier daily totals remain included in charts and annual listening-time summaries. The dashboard explains when detailed history began. Statistics stay local and are not transferred through LAN synchronization.

## Download and update

Download **Shard-0.1.12-Setup-x64.exe** for **Windows 10 (2004+) / Windows 11 x64**. The installer bundles yt-dlp, FFmpeg, ffprobe, Node.js, and the Visual C++ runtime; no separate Rust or media-tool installation is needed.

The accompanying `.sha256` file provides the installer checksum. The payload manifest and verification report are included as separate release assets.

This is a Windows release. The Android app version is unchanged.
