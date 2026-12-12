# Shard 0.1.18 — Audio, Database & Release Fixes

Shard 0.1.18 improves Windows audio worker lifetime handling, fixes contention
between statistics writers, and makes repeat release runs handle existing
GitHub Releases correctly.

## Windows audio

- Each audio worker explicitly initializes Windows COM before using CPAL.
  A shared multithreaded COM apartment stays alive for the process lifetime,
  so CPAL's cached device enumerator can survive successive player workers.
- Tests that simulate playback without audio devices now avoid native device
  enumeration, including when changing the selected output.
- Player tests wait for the final worker to shut down. A new Windows regression
  test repeatedly creates players, enumerates devices, and shuts down cloned
  player handles.
- Tests require an explicit playback/statistics flush acknowledgement and allow
  additional time for slow CI storage before reporting a timeout.

These changes address a COM lifetime issue found while investigating a Windows
CI access violation. The original runner crash was not reproduced locally;
the previously failing playback test and the new regression test pass locally.

## Statistics and SQLite

- Statistics services sharing a library handle serialize recording and setting
  writes before opening their SQLite connections. Repeated commits from one
  writer can no longer exhaust another local statistics writer's busy timeout.
- The existing concurrency regression checks that four writers retain every
  increment across all listening history tables.
- Statistics errors include the failed operation, making database failures
  easier to diagnose in the error log.

## Release workflow

- Repeating a release run succeeds without rebuilding or uploading files when
  the published release already has all four Windows package assets.
- A published stable release with no Windows package assets can receive the
  verified installer, checksum, payload manifest, and verification report.
- Published assets are never overwritten. A partially uploaded published
  package reports an actionable error requiring a new version tag; draft assets
  can still be replaced before publication.
- Nine release state fixtures run as part of Windows quality checks.

## Download and compatibility

Download **Shard-0.1.18-Setup-x64.exe** for **Windows 10 (2004+) / Windows 11 x64**.
The installer includes the optimized application, yt-dlp, FFmpeg, ffprobe,
Node.js, the Visual C++ runtime, and dependency licenses. Installation does not
require administrator rights or a separate Rust installation.

This update includes the cookie handling, SQLite lock contention, FFmpeg test
discovery, and Inno Setup discovery fixes from 0.1.17. Direct Chrome cookie
extraction still depends on browser profile access and Windows encryption
support; an exported Netscape cookies.txt remains available as an alternative.

Updating preserves your library, playlists, favorites, listening history, and
preferences. The database schema and LAN protocol are unchanged.
