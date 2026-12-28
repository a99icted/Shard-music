English | [Русский](README.ru.md)

<p align="center">
  <img src="assets/shard.svg" width="128" height="128" alt="Shard logo">
</p>

<h1 align="center">Shard</h1>
<p align="center">Your music. On your device.</p>

<p align="center">
  <a href="https://github.com/a99icted/Shard-music/releases/download/v0.1.20/Shard-0.1.20-Setup-x64.exe"><img src="https://img.shields.io/badge/Windows_x64-Download_v0.1.20-0078D4?style=for-the-badge&amp;logo=github&amp;logoColor=white" alt="Download Shard 0.1.20 for Windows x64"></a>
  <a href="https://github.com/a99icted/Shard-music/releases/tag/v0.1.20"><img src="https://img.shields.io/badge/PC_Release-Notes-5965E0?style=for-the-badge&amp;logo=github&amp;logoColor=white" alt="Windows release notes"></a>
</p>

**Shard is a native Windows music player built with Rust and GPUI.** Listen to local music, organize playlists, download tracks from YouTube or import them through Spotify and Yandex Music links, and transfer music between devices on your local network. No browser engine is required.

This `main` branch contains the Windows app. Android development, its native bridge, build tools, and documentation live in [`codex/android-app`](https://github.com/a99icted/Shard-music/tree/codex/android-app).

## Features

- **Track JSON exchange on Windows:** Settings → Storage → Import and export saves all tracks or several selected playlists with metadata, shared tracks stored once and playlist order retained. Export switches between Local (playlist search, Save selected above the list and a scroll-to-top arrow) and Internet (read a Spotify, Yandex Music or YouTube link and save its track list without downloading audio). Drop a file onto the dashed import area or click it to choose a file; Shard detects Shard, Spotify account/API and YouTube / yt-dlp JSON, validates it, and offers downloads after review. Duplicates are reused automatically. See [Track exchange](docs/TRACK_EXCHANGE.md).

- **Daily Mix on Windows:** Home offers up to four playlists named **Mix #1–#4**, refreshed once a day from local listening history, favorites, artist affinity, and track age. The mixes balance recent favorites, all-time favorites, rediscovery, and fresh additions, with artist diversity and a target of 40 tracks. Smaller libraries receive fewer or shorter mixes; insufficient eligible tracks show an empty state. Ignored tracks and missing or empty audio files are excluded. Collapse the section with its heading; the circular-arrow refresh icon appears only while expanded. Mixes stay on the device and use no ML, embeddings, audio analysis, or recommendation APIs. See [Daily Mix](docs/DAILY_MIX.md).
- **Discord Rich Presence on Windows:** **Settings → Integrations** offers an enable switch, an editable Discord Application ID, connection status, and controls for track title, artist, progress, artwork, button, and paused activity. Public track covers carry a small SHARD badge. For YouTube downloads, Shard looks up the Spotify cover by track metadata and falls back to the YouTube thumbnail if no match is available. Activity follows playback and seeks while Shard is minimized, reconnects when Discord restarts, and clears on stop or exit. Requires the Discord desktop app with activity sharing enabled; integration is off by default and needs no account token. See [Discord integration](docs/discord.md).
- **Batch metadata editing:** selected-track actions can assign one artist to all selected tracks, replace entire titles, or replace/remove a literal fragment of each title. Artist and title changes can be combined. Preview the results before saving; invalid titles or database errors roll back the entire batch. **Ctrl+A** selects the current playlist or filtered list while text fields retain normal text selection. See [Batch metadata](docs/BATCH_METADATA.md).
- **Listening analytics on Windows:** Settings → Statistics shows listening time, top tracks and artists by period, a chart across years, and a monthly chart for the selected year. Turn collection off without deleting your saved history. The compact Home widget includes a seven-day chart and a link to the full dashboard.
- **Year in review:** revisit annual listening time, unique tracks and artists, Top 5 rankings, and your busiest day and month. From December 28 through January 11, a festive banner invites you to open the ending year's review. After the first viewing, a small festive shortcut below Settings replaces the banner for the rest of that season.
- **Clearer Windows navigation:** settings categories live in a grouped left sidebar. Customization uses text tabs and a compact Classic / Glassmorphism switch. Audio uses a device dropdown and toggle switches; Storage and Updates use compact action rows.
- **Context menus:** track and playlist actions open beside the ⋯ button or the pointer, with compact rows, separators, scrolling, and no screen dimming. Right-click a track to open its menu. Forms, playlist selection, merging, and deletion confirmations still use dialogs.
- **Multi-track selection on Windows:** choose **Select** in a track's ⋯ menu, then use the checkboxes to select more tracks. A panel to the right of the queue lists the selection. Add tracks to the queue, an existing or new playlist, remove them from the current playlist, or delete them from storage with confirmation. Selection survives searches and playlist navigation.
- **Track checks on Windows:** **Settings → Storage → Check tracks** scans the library and removes database entries whose audio files are missing. It updates playlists and the queue and reports the result. Access or database errors roll back the check.
- **Windows styles:** Settings → Customization → Themes offers Classic, Glassmorphism, Webcore / Dreamcore, and Winamp. Winamp covers the library, search, every settings category, menus, dialogs and mini player. Winamp offers Modern (dark panels and a green accent) and Classic (Windows 95/98 gray chrome, navy title bars and Tahoma) variants with an independent saved selection. Both use compact beveled panels, a green display, live audio levels, separate volume and stereo balance controls; its bitrate indicator is an estimate marked `~`. Winamp uses one Play/Pause button and keeps Queue in the library. Its compact mini player retains the live audio visualization, timeline and volume controls. Web results, filters and context menus follow the selected style. Classic and Glassmorphism have their own color palettes, including a three-color Minimal palette. Glass has live sliders for backdrop blur (0–100%), transparency, shading and highlights, plus a reset button. At 0% the backdrop effect is disabled; positive values adjust Gaussian blur on the fully visible Windows Composition backdrop. Transparency is controlled separately. The native backdrop includes a baseline system blur. Glassmorphism uses one shared window surface with transparent layout regions and soft opacity fades at scrolling edges, restyles buttons, icons and inputs, and uses its own palette instead of custom backgrounds and header colors. Switching to Classic restores your saved appearance. The frameless window has custom window controls, native dragging and resizing.
- **Webcore / Dreamcore:** a Windows 95/98 desktop treatment with opaque gray windows, double bevels, square pressed controls and blue, teal or lilac title bars. A cached landscape supplies the desktop background; static scan lines and a subtle CRT vignette cover the interface without intercepting input. Home, library, web search, settings, footer and mini player share the style. Palette selection is independent, and the saved Frutiger Aero key remains compatible. The exclusive nnstreamercha companion breathes above the timeline using four cached poses (192 KiB), including in the mini player.
- **Particles:** Settings → Customization → Particles has independent switches for falling snow and twinkling lights along the top of the player.
- **Compact playback:** below 640 px wide or 360 px high, the window becomes a mini player with artwork, track information, playback controls and seek bar. Expand returns to the full interface. Pin the mini player above other windows; returning to the full interface clears the pin. Narrow normal windows use a compact footer; the queue replaces the main page below 1100 px instead of covering controls. Glass queue regions share the transparent window backdrop.
- **Ignored tracks:** keep a track in your library and playlists while excluding it from the normal queue. Ignoring removes its favorite status and immediately skips it if it is playing. Direct playback remains available.
- **Artwork:** embedded tags, YouTube thumbnails and Spotify / Yandex Music metadata supply track and playlist covers. Shard removes black bands from letterboxed YouTube thumbnails and center-crops them to a square when saving. Fetch missing covers for an existing library without downloading audio again.
- **Connected devices:** a settings tab shows the current LAN pairing, device details, manual library transfer and progress, including connections through local hotspots.
- **Favorites:** a built-in playlist with persistent favorite status shared across playlists. The ⋯ menu adds tracks to regular playlists.
- **Yandex Music:** import tracks, albums and public playlists by link. Public metadata supplies titles and artists; matching audio is downloaded from YouTube.
- **LAN synchronization:** enable Settings → Synchronization on two devices and paste one client's code into the other. Send a track or playlist, including Favorites, from its ⋯ menu, with progress on both clients.
- **Your local library:** import audio files, manage the queue, shuffle, repeat, and edit track titles and artists.
- **YouTube downloads:** save a track or an entire playlist as MP3.
- **Spotify links:** import tracks, albums, and public playlists. Shard reads public metadata, finds matching audio on YouTube, and preserves track names, artists, and order. No Spotify account or API key required.
- **Personal playlists:** edit names, choose covers and backgrounds, adjust blur, and pick a header color with compact sliders or HEX. An icon switches between ordered playback, shuffle and shuffle with autoplay without starting music.
- **Make it yours:** independent Classic and Glassmorphism palettes and a Russian / English interface, switchable without restarting. Glass highlights default to 5%.
- **Everyday playback:** listening statistics, a library that survives restarts, and tray and taskbar controls.
- **Collapsible Windows sidebar:** use the top button to show just the logo and playlist icons, with names on hover. The layout is remembered after restarting. A heart in the player bar lets you favorite the current track.

Spotify and Yandex Music supply metadata; the audio is downloaded from YouTube. Availability depends on public metadata and accessible YouTube videos. Failed tracks appear in the import report; completed downloads stay in your library. Download only content you have permission to save.

The desktop home page initially shows two rows of playlists, with a button to expand the rest. Playlist menus can merge two collections into a new playlist, preserving order and removing duplicate track IDs while keeping both originals.

On Windows, music links enter a sequential download queue. A sidebar progress card appears only while downloading; the queue and last 20 reports are also accessible through **Add music**. Stop the active download or remove waiting jobs. Stopping a job keeps imported tracks and proceeds to the next one. Downloads and reports last for the current app session. Playback and playlist customization remain available during downloads.

On Windows, **Add music** has separate **Warn about duplicates** and **Ignore duplicates** settings. As with synchronization, warnings are on and ignoring is off by default: choose to download a copy or reuse an existing track, individually or for all detected matches. With warnings off, the selected policy applies automatically. Source URLs, title, artist and duration (within 3 seconds) are checked before downloading, including repeated entries within a collection. Incomplete metadata is checked again after downloading and before importing, including a file-content comparison. Skipping a duplicate adds the existing track to the new playlist without another audio copy; entries with missing audio files are not reused. Cancelling a review stops the current download, then the queue continues and already saved tracks remain. Download preferences are saved independently of synchronization preferences.

Artwork comes from embedded tags, Spotify / Yandex Music metadata and YouTube thumbnails. Imported albums automatically receive a playlist cover; adding a track can fill a missing playlist cover. Manual covers take priority. Fetch missing covers in **Settings → Storage**; the operation supports cancellation and does not download audio again. Windows also offers **Open storage folder**.

Spotify playlists and albums are fetched in pages, checking the complete item count. Tracks imported from a Spotify playlist use their own Spotify artwork, falling back to the matched YouTube thumbnail if it is missing or cannot be downloaded. The playlist cover represents only the collection. Album imports retain their album artwork for tracks.

Spotify covers also take priority for other downloaded tracks, track search previews and Discord Rich Presence. Shard searches public Spotify metadata by title and artist, accepts matching titles/artists and a duration difference of at most ten seconds when both durations are known, and preserves recording labels such as Live and Remix. No Spotify login is required. Lookups run in workers and use bounded caches; unavailable Spotify metadata or unmatched tracks keep their original artwork. To replace old YouTube thumbnails in an existing library, use **Settings → Storage → Track covers from Spotify → Refresh artwork**. Successfully upgraded covers are remembered; audio is not downloaded again.

Windows artwork has two local versions: a normal cover (640 × 640 for new imports) and a 96 × 96 preview for track rows, the player and small playlist cards. Existing covers receive previews in the background without blocking library navigation. The decoded image cache is limited to 96 entries / 32 MiB and releases unused GPU image slots; the sidebar only creates visible playlist rows. These limits apply to the desktop image cache, not total application memory.

Choose **Ignore track** from a track's **⋯** menu or use the ban icon beside the playback timeline. Ignored tracks have a badge and remain in the library and playlists, but are excluded from the normal queue, shuffle, autoplay and repeats. An explicit direct play is allowed once. Ignoring clears Favorites; removing the ignore flag does not restore the favorite. **Settings → Ignoring** lets you play a track, unignore it, delete its stored audio, or delete all ignored tracks with confirmation.

On Windows, the mode icon in the collection header and player bar cycles through ordered playback, shuffle and shuffle with autoplay. Switching modes never starts music; new installations use ordered playback. In the third mode, reaching the end of a queue adds up to 20 random library tracks, preferring tracks absent from the current queue. Further passes avoid immediately repeating the current track. Repeat modes take priority; a single-track library stops when repeat is off. The mode survives restarts.

The Windows home page puts the top three tracks first, with ranking and subtle gradients. The lower activity widget keeps Today / Month / Year totals, thin bars for the last seven days, exact-time hover tooltips, a collapse button, and **Details →** linking to **Settings → Statistics**.

**Settings → Statistics** includes totals for today, the last seven days, the current month, the current year, and all time. Switch top-track and top-artist rankings between Month, Year, and All time; Year follows the selected year. Browse the saved years and their monthly charts. Disabling **Collect listening statistics** stops new records without interrupting playback or deleting history. Pauses and seek jumps are excluded from listening time. History stays local and is not sent through LAN synchronization.

Detailed records preserve track titles and artists after library deletion, and no automatic yearly reset removes past listening data. Upgrading keeps existing daily totals and the all-time ranking. Older sessions did not contain dates, so they cannot be reconstructed into historical monthly/yearly rankings or unique-track/artist counts; the dashboard explains when detailed history began. Earlier daily totals still appear in charts and annual listening-time summaries.

Open **Year in review** in Statistics for annual totals, unique tracks and artists, Top 5 tracks and artists, and the busiest day and month. Reviews remain available outside the holiday season. Between December 28 and January 11 inclusive, a banner with multicolored lights and evergreen branches appears until that year's review is opened. Viewing is remembered across restarts; the banner is then replaced by a festive shortcut below Settings until January 11. January shows the previous year's review. The Shard logo wears a Santa hat from December 1 through January 30.

Windows storage controls are in **Settings → Storage**. To relocate the library, choose **Change storage** and select a parent folder. SHARD creates a new `SHARD` folder there, copies music, artwork, playlists and settings, verifies the database and restarts. An existing destination is never overwritten; the original library remains as a backup. Finish downloads and synchronization before moving. Paths set through `SHARD_DATA_DIR` / `LOZEX_DATA_DIR` must be changed through the environment variable instead.

**Clear storage** asks for confirmation, then removes tracks, their covers and transfer cache from the current library. Playlists remain empty, with their appearance, settings and listening totals preserved. External import sources and previous relocation backups are kept.

On desktop, **Settings → Audio** selects a specific audio output or the system default. The selection is saved, and switching preserves the track, position and pause state. If the selected device is lost, playback tries the system output; stalled audio streams are reopened automatically. With no output device, audio is still decoded at real-time speed and the queue continues; a reconnected device resumes at the current position. **Local playback** can be disabled while keeping the OBS stream running.

**Soundpad** in **Settings → Audio** mixes your voice and Shard music inside Shard. With a virtual audio cable installed in Windows, select your physical microphone and the cable playback device (for example, **CABLE Input**) in Soundpad. Select the matching recording device (**CABLE Output**) as the microphone in Discord or the game. Keep your headphones or speakers selected for local playback. When Soundpad is on, the headphones and microphone mix have independent music volume controls. Pausing the music leaves your microphone live. Device choices and volume are saved, and Soundpad starts off on each launch.

OBS has three capture options:

- **Application Audio Capture**: select Shard in OBS. This needs an active Windows endpoint, including HDMI or a virtual device.
- **Virtual cable**: select an already installed virtual output in Shard and its corresponding input in OBS. Drivers are installed separately.
- **Audio stream for OBS**: enable it in **Settings → Audio** and copy the URL displayed in settings (normally `http://127.0.0.1:17863/audio.wav`). Add an OBS **Media Source**, uncheck **Local File**, paste the URL, set **Input Format** to **wav**, and uncheck **Close file when inactive**. This works without any audio devices. Pausing or finishing the queue keeps the connection alive with silence. Restart the OBS source after restarting Shard if it does not reconnect automatically.

Shard volume applies to the OBS stream. Disable **Local playback** while retaining the desired player volume if only viewers should hear the audio. Use one capture method per scene to avoid duplicate sound. The stream is 48 kHz stereo 16-bit PCM, is available only on this computer, and accepts up to four clients. Each PCM queue is limited to 80 ms; slow clients cannot block playback. If the preferred port is busy or reserved by Windows, Shard selects an available loopback port. Copy the actual URL from settings into OBS; update the OBS source if that URL changes after a restart.

**Settings → Customization → Backgrounds** and the playlist editor accept PNG/JPEG/WebP up to 25 MB, GIF and video (MP4, WebM, MKV, MOV, AVI, M4V) up to 250 MB. Animation loops silently and supports blur from 0–40. GIF and video require bundled FFmpeg or tools installed with `scripts/setup-youtube.ps1`. Frames are decoded sequentially with a bounded queue, up to 960 pixels on the longest side and 24 fps.

**Settings → Customization → Pets** offers a sleeping cat, nesting bird, dancing cats, a pixel frog and a piglet (sleeping and blinking). The frog has sleeping, blinking, breathing, dreaming, headphone, grooving and melancholy smoking loops. Dreaming has no sleep symbols; the melancholy frog has fading smoke and a softly glowing cigarette ember. Both the frog and cat offer pixel headphone and grooving variants with floating, fading notes instead of sleep symbols. All pets use a 64 × 48 pixel display area, about 25% smaller than before, without changing the controls or progress bar position. The eight selected frames use 96 KiB of pixel data; variant previews add at most 672 KiB while these settings are open. These are sprite budgets, not total application memory.

**Settings → Customization → Cursor** independently enables a kitten, frog or piglet that follows the pointer inside the app window. It lets clicks through, settles beside a stationary pointer, and pauses in an inactive window. The selected pet uses 216 KiB of sprite pixels for four directions (left, right, front and back). Speed is adjustable from 20% to 150%, defaulting to 50%; changing it preserves position and animation phase without changing the running frame rate. Movement follows window frames; settled pets schedule no updates.

Fullscreen playback retains the active app or playlist background, including animated media and blur, without starting a second decoder.

## Install

Choose an asset from [Releases](https://github.com/a99icted/Shard-music/releases):

| Platform | Version | Asset |
| --- | --- | --- |
| Windows 10 (2004+) / Windows 11, x64 | 0.1.20 | [Shard-0.1.20-Setup-x64.exe](https://github.com/a99icted/Shard-music/releases/download/v0.1.20/Shard-0.1.20-Setup-x64.exe) |

A SHA-256 file accompanies the installer.

**Windows 10 (2004 or later) / Windows 11, x64.** The installer includes the player, yt-dlp, FFmpeg, ffprobe, Node.js, and the Visual C++ runtime. No separate Rust or Node.js installation is needed. Installation requires no administrator rights; uninstalling preserves your music and settings.

## Quick start (Windows)

Search on Home and in the library uses an animated icon-only toggle: **folder** for the local library and **globe** for YouTube. Local search finds only tracks by title or artist. In Internet search, the filter icon inside the search field opens three checkboxes: Tracks, Albums and Playlists. Selected types constrain YouTube requests; changing filters refreshes results after 280 ms, and clearing all checkboxes stops search. YouTube suggestions are requested after 250 ms; matching cached completions appear immediately and HTTP connections are reused. Search uses YouTube Music directly, falling back to yt-dlp only when no tracks are found; choose a suggestion or press Enter / Search. Results include artwork and a Track, Album or Playlist badge, plus track duration and available YouTube play counts. ▶ streams audio in the player without importing an audio file. Playback preparation and buffering show animated indicators. Duration is resolved before playback; the timeline supports seeking and excludes buffering silence. Suggestions are cached for ten minutes and results for two minutes within the session. The circular + queues a download, a rotating indicator means queued or downloading, and ✓ marks a track already in your library. Downloads keep the results open. Expand albums and playlists to access individual tracks, Play all and Download all. Download all creates a separate collection in the playlist sidebar with the original name, artwork and track order; existing tracks are included according to the duplicate settings; the external link opens the original YouTube page. Online playback and downloads need yt-dlp and its bundled components, or the tools installed by `scripts/setup-youtube.ps1`.

The **Use cookies** toggle in Add music and Downloads is off by default. Enabling it without a saved file opens a picker for an exported **Netscape cookies.txt**, the same format used by spotDL's `--cookie-file`. Shard validates the export and gives each download client its own temporary copy, so simultaneous downloads do not overwrite the original file or each other's cookies. The selection is saved and captured when each download is queued, including Spotify and Yandex Music links. Chrome remains an explicit alternative using `yt-dlp --cookies-from-browser chrome`. Its cookie database can be missing, locked or protected by Windows encryption; those errors now identify the browser database and explain how to use an exported file. A browser SQLite `Cookies` database or JSON export cannot be used as cookies.txt.

Open **Error log** from Settings, Downloads, or a notification. It keeps the latest 100 errors from the current session with a short reason and UTC time. Expand an entry to see the original message and available error code, and copy an entry or the entire log. Dismissing a notification keeps its log entry until the app exits.

1. Click **Add music** to select local files or paste a YouTube / Spotify / Yandex Music link.
2. Open a playlist, optionally choose a mode using its icon, and press **Listen**.
3. Use the **pencil** in the playlist header to edit its name and appearance. An empty name keeps the previous one. The **⋯** menu contains track selection and playlist deletion.
4. Open **Settings → Customization / Language** to change the theme, background, or interface language.
5. Mark tracks with the heart to collect them in **Favorites**. To send music to another device, open **Settings → Synchronization** on both devices and pair them with a connection code. Send a track or playlist from its **⋯** menu, or use **Synchronize all tracks** in settings or the library.
6. Open **Daily mixes** on Home and choose a mix, or use its circular-arrow icon to refresh. The section heading collapses the cards and refresh control.
7. To clean up track metadata, open a playlist, press **Ctrl+A**, and choose **Edit titles and artists…** from selected-track actions. Enable **Shared artist** and use **Replace text** with an empty replacement to remove an artist prefix from every matching title. Matching includes case and trailing spaces; audio files and embedded tags are not rewritten.
8. For Discord activity, open the Discord desktop app, allow activity sharing, and enable **Settings → Integrations → Discord Rich Presence** in Shard. Keep the supplied Application ID or apply your own. Track artwork is enabled by default when a public image URL is available. The **Listen to SHARD** button is visible to other users and opens the [Shard project on GitHub](https://github.com/a99icted/Shard-music); Discord hides the button on your own profile.

The window close button hides Shard in the tray and keeps music playing. Choose **Exit** from the tray menu to quit. Launching Shard again brings the existing window forward.

Music and settings default to `%LOCALAPPDATA%\Shard\Shard\data`. Settings shows the current path and lets you relocate storage. Removing a playlist leaves its tracks in your library.

LAN synchronization sends a track, playlist or the entire library. Collection
transfers open duplicate options: warnings default to on, and **Ignore duplicates**
defaults to off. Skip/reuse matches or send additional copies, individually or for
all matches. Sending a growing playlist again adds its new tracks. Retry an
interrupted transfer to resume from the saved position, including after an app
restart. Ignore flags, deletions, external cover files, backgrounds, statistics and settings are not transferred. Embedded covers travel with the audio file. Favorites are added on receipt; removals are not mirrored. Devices
must reconnect after synchronization restarts, and both clients must support
protocol version 2. See [docs/LAN_SYNC.md](docs/LAN_SYNC.md) for details and limits.

Daily Mix playlists are generated locally and cannot be sent over LAN. Discord preferences and listening history also remain local.

**Live synchronization is not implemented in these builds.** Remote playback, automatic action / flag synchronization, phantom tracks and per-device statistics remain future work. The Connected devices tab currently shows one pairing for the active session; it does not represent a persistent online device list.

## Build from source

Requires [Rust stable](https://rustup.rs/) with the MSVC toolchain and [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with **Desktop development with C++** and **Windows SDK**. For downloads, install [Node.js LTS](https://nodejs.org/) or [Deno](https://deno.com/).

```powershell
.\scripts\setup-youtube.ps1
cargo run --locked
```

The setup script downloads yt-dlp, FFmpeg, and ffprobe into `tools` and verifies their SHA-256 checksums. Run `.\scripts\setup-youtube.ps1 -Update` to refresh existing tools and their license notices. Installer packaging refreshes them automatically. Local playback works without these tools. Keep `vendor/gpui` and `vendor/proc-macro-error2` in the checkout: they contain the compiler compatibility fixes used by Shard. See [Build quality](docs/BUILD_QUALITY.md) for the checks and patch details. Quit the development build through its tray menu before rebuilding.

```powershell
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --lib --bins --tests -- --test-threads=1
.\scripts\package-windows.ps1
.\scripts\verify-windows-package.ps1
```

The packaging script builds the release and writes the installer, SHA-256 checksum, and payload manifest to `dist`. On first use, it downloads verified Node.js and Inno Setup packages. The MSVC redistributable CRT must be available in Visual Studio Build Tools; use `-RuntimeDirectory` to specify its directory. `-SkipBuild` reuses `target/release/shard.exe`.

The verification script checks the current staged payload, manifest, executable versions, architecture and installer checksum. It requires the packaging staging files and does not install over your existing copy.

Rust core tests can run without desktop dependencies using `cargo test --locked --no-default-features --lib --test library -- --test-threads=1`.

Keep build output, downloaded tools, caches and personal libraries out of commits. See [CHANGELOG.md](CHANGELOG.md) for release history, [Build quality](docs/BUILD_QUALITY.md) for checks, and [Platform branches](docs/BRANCHES.md) for the repository split.

## Support Shard

If you'd like to support Shard's development, you can donate to one of these wallets:

| Coin / network | Wallet address |
| --- | --- |
| GRAM (TON) | `UQDhOStCTVs8CYld6vAJi_wEbaAdzudKKmodxW68oy7R1K81` |
| ETH (ETH) | `0xa0206Dc84e56b49480319CdC6A6A9c983747d4BC` |
| BTC (BTC) | `bc1qzlnzamh2krcsdfgjwfnmz8xst65vzuxyawjcc8` |
| SOL (SOL) | `6oFWiDemRLD5NsvfFr1fdEWAjYQJmuhDKUnWEfdnqAjs` |

## License

[MIT](LICENSE). Third-party components and their licenses are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
