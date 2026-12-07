# Discord Rich Presence

The desktop app offers **Settings → Integrations → Discord Rich Presence**. Enable it to share the currently playing track with the local Discord desktop client. Discord must allow activity sharing. This integration is off by default and remembers the choice and individual visibility settings in the existing profile.

The default Application ID from the `discord` branch is `1575139799688286309`. No bot token, user token, OAuth login or Spotify credentials are needed. The name at the top of the activity is controlled by the Discord application; it cannot be hidden independently. The Application ID field allows using another application. A build may override the default with `SHARD_DISCORD_APPLICATION_ID`.

The activity uses the Listening type, the track title in `details`, the artist in `state`, and start/end timestamps derived from actual playback position and duration. Track switches and seeking recalculate the timestamps. Regular playback does not resend the card each second. Unknown duration shows elapsed time only. Pause hides the card by default; the optional paused card uses a static time string rather than a running countdown. Stop, disabling the integration, and exiting Shard clear the activity.

**Track artwork** is enabled by default and can be switched off separately. The activity sends a public HTTPS image URL in `assets.large_image`, replacing the application icon. Search previews reuse their existing thumbnail URL. Library tracks resolve the original source: Spotify oEmbed (with the existing embed parser as a fallback), public Yandex track metadata, or a YouTube thumbnail. A separate worker coalesces track changes and keeps a bounded cache; metadata requests never block playback, the UI, or Discord IPC. Late results for a previous track are discarded. The image has no `large_text` caption, because Discord can display it as an extra line duplicating the track and artist. Paused cards can keep their artwork.

Discord fetches images itself, so a local file path or embedded cover cannot be shared directly. Shard does not upload local artwork. Local-only tracks, unavailable metadata, and disabled artwork fall back to the **application icon** configured in the Developer Portal. A library track's source must identify an actual track, not a playlist or album, so a collection cover cannot be mistaken for track artwork. Local/LAN URLs and URLs containing credentials are rejected.

The **Слушать SHARD** button contains the canonical Spotify track URL when the library entry has one. For other sources it opens an encoded Spotify search using track title and artist. Search does not guarantee an exact match. The URL is stored behind the button label, without displaying a raw link. Title, artist, time and button visibility can be changed separately. Leaving the button enabled still lets someone open the song/search, even if the title is hidden. This is a custom Rich Presence activity, without Spotify account linking or Spotify's native Listen Along feature. **Discord displays Rich Presence buttons only to other users, hiding them on your own profile.** Test the button from another account or have a friend view the profile; see the [official button documentation](https://docs.discord.com/developers/discord-social-sdk/development-guides/setting-rich-presence#setting-buttons).

Implementation: `src/discord.rs` uses local Windows named pipes `discord-ipc-0` through `discord-ipc-9`, a version 1 handshake and `SET_ACTIVITY`. One background worker reads the latest snapshot, polls nonblocking IPC, responds to pings, waits for READY/command acknowledgements, bounds frame sizes, and reconnects after Discord restarts. It never retains the user/account data from READY. A rejected command is surfaced in settings rather than reporting a successful connection. No RPC traffic runs on the UI/audio thread, and disabled integration never connects. This initial implementation supports Windows desktop.

Validation:

- `cargo check --locked --all-targets`
- `cargo test --locked --no-default-features --lib discord:: -- --test-threads=1`
- `cargo test --locked --no-default-features --lib preferences::tests::`
- `cargo run --example layout_preview -- 1100 760 --integrations` opens settings on a temporary library; the preview does not enable sharing by itself.

IPC tests use unique named pipes rather than the real Discord client. They exercise fragmented frames, handshake, ping/pong, activity acknowledgements, clearing, delayed client startup/reconnection, and disabling. Artwork tests cover visibility, paused cards, track changes, private URL rejection, and late lookup results without network access. The optional ignored test `discord::tests::ipc::local_discord_accepts_shard_application_id` performs only a handshake with a running Discord desktop client and publishes no activity.

The integration was ported from the local `discord` branch into the current desktop settings. It uses the existing settings writer and playback snapshots, including streamed previews and the duration reported by the player. It does not require a database migration, and old settings load with the integration disabled.
