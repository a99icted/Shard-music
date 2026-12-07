CREATE TABLE IF NOT EXISTS tracks (
    id INTEGER PRIMARY KEY,
    title TEXT NOT NULL,
    artist TEXT NOT NULL DEFAULT '',
    source_url TEXT,
    file_path TEXT NOT NULL UNIQUE,
    duration_ms INTEGER,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS playlists (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS playlist_tracks (
    playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
    track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
    position INTEGER NOT NULL CHECK (position >= 0),
    PRIMARY KEY (playlist_id, track_id),
    UNIQUE (playlist_id, position)
);

CREATE INDEX IF NOT EXISTS playlist_tracks_track_id ON playlist_tracks(track_id);

-- Daily mixes are local system playlists; LAN transfers never export this marker.
CREATE TABLE IF NOT EXISTS daily_mixes (
    playlist_id INTEGER PRIMARY KEY REFERENCES playlists(id) ON DELETE CASCADE,
    mix_type TEXT NOT NULL UNIQUE CHECK (mix_type IN
        ('daily_recent','daily_classic','daily_rediscover','daily_fresh')),
    generated_day TEXT NOT NULL,
    generated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
-- Remember successful generation even when there are too few eligible tracks.
CREATE TABLE IF NOT EXISTS daily_mix_state (
    id INTEGER PRIMARY KEY CHECK (id=1),
    generated_day TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS favorites (
    track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
    added_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS ignored_tracks (
    track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS sync_tracks (
    content_hash TEXT PRIMARY KEY,
    track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS sync_playlists (
    source_device TEXT NOT NULL,
    source_playlist TEXT NOT NULL,
    playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
    PRIMARY KEY(source_device, source_playlist)
);

CREATE TABLE IF NOT EXISTS sync_file_index (
    track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
    content_hash TEXT NOT NULL,
    size INTEGER NOT NULL,
    modified TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sync_outgoing (
    scope TEXT PRIMARY KEY,
    fingerprint TEXT NOT NULL,
    transfer_id TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sync_receipts (
    source_device TEXT NOT NULL,
    transfer_id TEXT NOT NULL,
    fingerprint TEXT NOT NULL,
    PRIMARY KEY (source_device, transfer_id)
);

CREATE TABLE IF NOT EXISTS sync_origins (
    source_device TEXT NOT NULL,
    source_track TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
    PRIMARY KEY (source_device, source_track, content_hash)
);

CREATE TABLE IF NOT EXISTS playlist_appearance (
    playlist_id INTEGER PRIMARY KEY REFERENCES playlists(id) ON DELETE CASCADE,
    cover_path TEXT,
    cover_color INTEGER CHECK (cover_color BETWEEN 0 AND 16777215),
    header_color INTEGER CHECK (header_color BETWEEN 0 AND 16777215)
);

CREATE TABLE IF NOT EXISTS listening_days (
    day TEXT PRIMARY KEY,
    listened_ms INTEGER NOT NULL CHECK (listened_ms >= 0)
);

CREATE TABLE IF NOT EXISTS listening_sessions (
    id TEXT PRIMARY KEY,
    track_id INTEGER REFERENCES tracks(id) ON DELETE SET NULL,
    listened_ms INTEGER NOT NULL CHECK (listened_ms >= 0)
);
CREATE INDEX IF NOT EXISTS listening_sessions_track ON listening_sessions(track_id);

-- Historical identities deliberately outlive library tracks (and reused integer IDs).
CREATE TABLE IF NOT EXISTS listening_track_keys (
    track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
    track_key TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16))))
);
CREATE TABLE IF NOT EXISTS listening_entries (
    session TEXT NOT NULL,
    day TEXT NOT NULL,
    track_key TEXT NOT NULL,
    title TEXT NOT NULL,
    artist TEXT NOT NULL,
    threshold_ms INTEGER NOT NULL,
    listened_ms INTEGER NOT NULL CHECK (listened_ms >= 0),
    PRIMARY KEY (session, day)
);
CREATE INDEX IF NOT EXISTS listening_entries_day ON listening_entries(day);
CREATE TABLE IF NOT EXISTS listening_legacy (
    track_key TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    artist TEXT NOT NULL,
    plays INTEGER NOT NULL,
    listened_ms INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS listening_options (
    id INTEGER PRIMARY KEY CHECK (id=1),
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0,1)),
    detail_started_day TEXT NOT NULL DEFAULT (date('now','localtime'))
);
INSERT OR IGNORE INTO listening_options(id) VALUES (1);
CREATE TABLE IF NOT EXISTS listening_review_views (
    year INTEGER PRIMARY KEY,
    viewed_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS backgrounds (
    scope_id INTEGER PRIMARY KEY CHECK (scope_id >= 0),
    playlist_id INTEGER UNIQUE REFERENCES playlists(id) ON DELETE CASCADE,
    original_path TEXT NOT NULL,
    display_path TEXT NOT NULL,
    blur INTEGER NOT NULL CHECK (blur BETWEEN 0 AND 40),
    CHECK ((scope_id = 0 AND playlist_id IS NULL) OR
           (scope_id > 0 AND playlist_id IS NOT NULL AND scope_id = playlist_id))
);
