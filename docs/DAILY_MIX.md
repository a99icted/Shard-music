# Daily Mix

Daily mixes use local metadata, favorites and listening history only. There are
no recommendation requests, model dependencies, embeddings or audio analysis.

`DailyMixService` in `src/daily_mix.rs` exposes `ensure_daily_mixes()`,
`regenerate_daily_mixes()` and `list_daily_mixes()`. Windows ensures mixes on
startup and when Home reloads, using a background worker. Home has a separate
Daily mixes section with themed cover icons. Click its heading to collapse or
expand the cards; the circular-arrow icon refreshes mixes. Existing playback queues are
not rewritten when a mix refreshes.

SQLite schema version 8 adds `daily_mixes` (a unique type and playlist reference,
local generation day and UTC timestamp) and `daily_mix_state` (one generation
day, including successful empty results). Existing playlist columns are unchanged.
Generation runs in one immediate transaction, reuses playlist IDs by type,
replaces ordered membership, and removes system mixes that no longer qualify.
User playlists, favorites and statistics are not modified by generation.

System playlists have `Playlist.mix_type`. They appear separately on Home and
are excluded from the user playlist sidebar. Their localized names are resolved
from the type when loading. **Daily mix playlists stay on their device:** LAN
export rejects them, and their context menu does not offer synchronization.
Individual tracks and the library can still transfer normally. Android core
also exposes `daily_mixes_ensure`, `daily_mixes_regenerate`, `daily_mixes_list`
commands; Compose UI is not included.

## Candidates and history

Ignored tracks are excluded. Adding a track to ignored removes it from system
mixes immediately, while preserving membership in user playlists. Candidate
files must pass the existing `TrackService::audio_path` managed-path validation
and exist as nonempty regular files. This follows the existing filesystem
validation; it does not decode files or detect all forms of codec corruption.

History joins current tracks through permanent `listening_track_keys`, avoiding
reused integer ID collisions. Fragments of a listening session across midnight
are summed before testing `listened_ms >= threshold_ms`, as in statistics.
Legacy history contributes only to lifetime totals; it has no invented dates.
Recent history covers 30 local calendar days, fatigue covers 7 days.

The four scores are weighted sums of:

| Mix | Main signals |
| --- | --- |
| Mix #1 (Recent favorites) | Recent plays and minutes, recent artist affinity, recency, favorites |
| Mix #2 (All-time favorites) | Lifetime plays and minutes, artist affinity, favorites, minus recent repetition |
| Mix #3 (Rediscovery) | Familiar artists, few plays, time since last listening, minus recent repetition |
| Mix #4 (Fresh additions) | Age since addition, with smaller listening, artist and favorite weights |

Play and time totals use `ln(1+x)` so a single heavily played track does not
dominate all scores. Artist names use lowercase and normalized whitespace.
Unknown artists share a single diversity bucket. Each previous appearance in
another mix costs 2.5 score points. A seeded daily jitter below 0.15 breaks ties;
25% of selection steps explore among the best three eligible candidates.

## Size and diversity

The target is 40 unique tracks. Selection finds the largest feasible size up to
40, with a minimum of 5. No artist may exceed 25% of the **final** size (integer
floor), and no artist may occur more than twice consecutively. Diversity may
reduce a mix below 30 tracks; if even five cannot satisfy the limits, no mix is
created and Home explains the empty state.

Libraries below 30 eligible tracks get Recent and All-time mixes. Larger
libraries also get Rediscovery, plus Fresh when at least five eligible tracks
were added within 30 days. Overlap is allowed with a score penalty, which lets
small libraries produce usable mixes. A refresh on the same day is deterministic
when metadata and listening history are unchanged. Adding music after an empty
generation requires Refresh mixes or the next day's ensure.

## Verification

Run `cargo test --locked --no-default-features --lib daily_mix` for the scoring,
diversity and temporary SQLite tests. LAN exclusion is covered by
`sync::tests::daily_mix_playlists_are_local_and_cannot_be_sent`. Migration tests
cover both v6 legacy history and v7 existing playlists.

For manual verification, open Home with at least five available tracks by five
artists, click Refresh mixes, open a card and start playback. With 30 or more
eligible tracks, check Rediscovery and (for recent additions) Fresh. Restart on
the same day: IDs and order remain stable. Ignore a mix member: it disappears
from system mixes. Verify user playlists, favorites and listening totals are
preserved, and that a system mix has no LAN send action.

An isolated Windows preview with 50 generated silent tracks and ten artists is
available without opening the user's library:

```powershell
cargo run --locked --example layout_preview -- 1100 780 --daily-mixes --tracks=50
```
