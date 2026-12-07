# Shard 0.1.14 — Webcore, Winamp & Terminal

Shard 0.1.14 adds three desktop styles, an animated Webcore companion, live audio visualization, stereo balance, and an always-on-top mini player.

## New desktop styles

- **Webcore / Dreamcore:** a landscape desktop with Windows 95/98 gray panels, double bevels, square controls, and blue, teal or lilac title bars. Static scan lines and a subtle CRT vignette complete the appearance without intercepting mouse input. The landscape and vignette are cached and reused.
- **Winamp:** choose Modern dark panels with a green accent or Classic gray chrome with navy title bars and Tahoma. Playback includes live audio levels, volume and stereo balance controls. The bitrate display shows an estimate marked `~`.
- **Terminal / CLI:** monospace text, bracketed commands, a text seek bar, an inverted current-track row, and audio visualization. Set the background and accent independently using HEX values or HSL sliders.
- The styles cover Home, the library, web search, settings, menus, dialogs and the mini player. Each style keeps its own saved appearance preferences. Classic and Glassmorphism remain available.

## nnstreamercha companion

- A new sleeping companion rests above the playback timeline in Webcore, including its compact mini player. Choose **nnstreamercha** in the pet settings; it can be turned off independently.
- Four unique poses form a reversible 3.2-second breathing cycle. Each pose is held for 400 ms.
- Reusing the reverse poses reduces prepared frame memory from **384 KiB to 192 KiB**. The settings preview updates at **2.5 Hz instead of 12.5 Hz**, matching its pose timing. Native-size frames avoid redundant resizing and extra decoded-image copying.
- The companion is exclusive to Webcore. Switching to another style hides it while retaining the saved selection.

## Performance and diagnostics

- Added an optional **FPS counter** in **Settings → Performance**. It measures submitted frames without forcing continuous rendering; a low reading while the interface is idle is expected.
- Improved scrolling in Dreamcore, including the annual listening review, by reducing decorative layout work, grouping CRT scan lines, and simplifying hard-shadow rendering.
- Optimized GPUI and Taffy in debug builds to reduce scene construction and layout overhead while keeping application debug assertions enabled.
- Removed redundant rendering during native Windows window movement and avoided unnecessary formatting in the renderer.
- Fixed artwork-cache maintenance so unused covers can be evicted and their GPU resources released as new artwork is loaded.

## Playback and Windows fixes

- Pin the mini player above other windows, then unpin it using the same control. Returning to the full interface clears the pin.
- Stereo balance updates during playback and is applied consistently to local output and the OBS audio stream. The audio visualization measures decoded samples without requiring an OBS listener.
- Fixed the Windows icon resource number used by GPUI. Debug preview windows and other application windows can now receive the Shard icon when they are created, independently of tray setup. Package verification checks icon loading at 16, 32, 48 and 256 pixels.
- Fixed Discord Spotify-search links for titles and artists containing reserved punctuation or Unicode.
- Improved listening-statistics transactions so concurrent database writers do not lose recorded listening time.

## Download and compatibility

Download **Shard-0.1.14-Setup-x64.exe** for **Windows 10 (2004+) / Windows 11 x64**. The installer includes the optimized application, yt-dlp, FFmpeg, ffprobe, Node.js, the Visual C++ runtime, and dependency licenses. No separate Rust or media-tool installation is required. Installation does not require administrator rights.

Your music library, playlists, favorites, ignored tracks, listening history and existing preferences are preserved. Saved Frutiger Aero appearance keys remain compatible with Webcore. This release does not change the database schema or LAN protocol. Android development continues in its separate branch.
