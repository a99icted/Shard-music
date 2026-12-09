use serde_json::json;
use shard::track_exchange::{self, Document, JsonFormat};

fn parse(value: serde_json::Value) -> anyhow::Result<track_exchange::ImportPreview> {
    track_exchange::parse(&serde_json::to_vec(&value)?)
}

#[test]
fn shard_round_trip_keeps_metadata_and_ordered_shared_memberships() {
    let value = json!({"format":"shard", "version":1,
        "playlists":[{"name":"Первый", "tracks":[1,0]}, {"name":"Second", "tracks":[0]}],
        "tracks":[{"title":"Песня", "artist":"Artist", "source_url":"https://youtu.be/first", "duration_ms":1234,
            "created_at":"2026-12-08 10:20:30", "favorite":true},
            {"title":"Local", "artist":"", "source_url":null, "duration_ms":null, "ignored":true}]});
    let imported = parse(value).unwrap();
    assert_eq!(imported.format, JsonFormat::Shard);
    assert_eq!(imported.document.downloadable_count(), 1);
    assert_eq!(imported.document.playlists[0].tracks, [1, 0]);
    let document: Document =
        serde_json::from_slice(&serde_json::to_vec(&imported.document).unwrap()).unwrap();
    assert!(document.tracks[0].favorite);
    assert!(document.tracks[1].ignored);
    assert_eq!(
        document.tracks[0].created_at.as_deref(),
        Some("2026-12-08 10:20:30")
    );
    assert_eq!(document.tracks[0].duration_ms, Some(1234));
    assert_eq!(document.playlists[1].tracks, [0]);
}

#[test]
fn spotify_api_handles_paging_multiple_artists_and_unavailable_entries() {
    assert!(parse(json!({"items":[{"track":{"name":"Wrong service", "external_urls":{"spotify":"https://youtu.be/abcdefghijk"}}}]})).is_err());
    let imported = parse(json!({"name":"Saved mix", "tracks":{"items":[
        {"track":{"name":"Song", "artists":[{"name":"One"},{"name":"Two"}], "duration_ms":180000,
            "uri":"spotify:track:4uLU6hMCjMI75M1A2tKUQC"}},
        {"track":null}, {"track":{"type":"episode", "uri":"spotify:episode:abc"}}
    ], "total":7, "next":"https://api.spotify.com/next"}}))
    .unwrap();
    assert_eq!(imported.format, JsonFormat::Spotify);
    assert_eq!(imported.document.tracks[0].artist, "One, Two");
    assert_eq!(
        imported.document.tracks[0].source_url.as_deref(),
        Some("https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC")
    );
    assert_eq!(imported.unavailable, 2);
    assert!(imported.partial);
    assert_eq!(imported.document.playlists[0].tracks, [0]);
}

#[test]
fn spotify_account_exports_and_library_are_detected() {
    let track = json!({"track":{"trackName":"Song", "artistName":"Artist", "trackUri":"spotify:track:4uLU6hMCjMI75M1A2tKUQC"}});
    let imported = parse(json!({"playlists":[{"name":"One", "items":[track.clone()]}, {"name":"Two", "items":[track]}]})).unwrap();
    assert_eq!(imported.document.playlists.len(), 2);
    assert_eq!(imported.document.playlists[0].tracks, [0]);
    assert_eq!(imported.document.playlists[1].tracks, [1]);
    let library = parse(json!({"tracks":[{"track":"Song", "artist":"Artist", "uri":"spotify:track:4uLU6hMCjMI75M1A2tKUQC"}]})).unwrap();
    assert!(library.document.playlists.is_empty());
    assert_eq!(library.document.tracks[0].title, "Song");
}

#[test]
fn ytdlp_playlist_and_single_video_convert_seconds_and_skip_deleted_videos() {
    assert!(
        parse(json!({"extractor":"vimeo", "title":"Other service", "id":"abcdefghijk"})).is_err()
    );
    let imported = parse(
        json!({"_type":"playlist", "title":"YouTube mix", "entries":[
            {"id":"abcdefghijk", "title":"Video", "uploader":"Channel", "duration":1.25},
            null, {"title":"[Deleted video]", "id":"deleted0000"}
        ]}),
    )
    .unwrap();
    assert_eq!(imported.format, JsonFormat::Youtube);
    assert_eq!(imported.document.tracks[0].duration_ms, Some(1250));
    assert_eq!(
        imported.document.tracks[0].source_url.as_deref(),
        Some("https://www.youtube.com/watch?v=abcdefghijk")
    );
    assert_eq!(imported.unavailable, 2);
    let single = parse(json!({"extractor":"youtube", "title":"Single", "webpage_url":"https://youtu.be/abcdefghijk"})).unwrap();
    assert!(single.document.playlists.is_empty());
}

#[test]
fn rejects_bad_structure_versions_memberships_durations_and_source_urls() {
    for value in [
        json!({}),
        json!({"items":[]}),
        json!([1, 2]),
        json!({"format":"shard", "version":2, "tracks":[]}),
        json!({"format":"shard", "version":1, "playlists":[{"name":"Bad", "tracks":[0]}], "tracks":[]}),
        json!({"format":"shard", "version":1, "tracks":[{"title":"", "source_url":null}]}),
        json!({"format":"shard", "version":1, "tracks":[{"title":"Bad", "duration_ms":-1}]}),
        json!({"format":"shard", "version":1, "tracks":[{"title":"Bad", "source_url":"https://youtube.com/playlist?list=PLx"}]}),
        json!({"format":"shard", "version":1, "tracks":[{"title":"Bad", "source_url":"file:///C:/secret"}]}),
        json!({"format":"shard", "version":1, "tracks":[{"title":"Bad", "source_url":"https://evil.example/audio"}]}),
        json!({"entries":[{"title":"Bad", "webpage_url":"https://youtu.be/abcdefghijk", "duration":"long"}]}),
        json!({"format":"shard", "version":1, "tracks":[{"title":"Bad", "favorite":true, "ignored":true}]}),
    ] {
        assert!(parse(value.clone()).is_err(), "accepted {value}");
    }
    assert!(track_exchange::parse(b"{broken").is_err());
    assert!(
        track_exchange::parse(&vec![b' '; track_exchange::MAX_JSON_BYTES as usize + 1]).is_err()
    );
}

#[test]
fn file_validation_accepts_utf8_bom_and_case_insensitive_json_only() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tracks.JSON");
    std::fs::write(
        &path,
        b"\xef\xbb\xbf{\"format\":\"shard\",\"version\":1,\"tracks\":[]}",
    )
    .unwrap();
    assert_eq!(
        track_exchange::read(&path).unwrap().document.tracks.len(),
        0
    );
    let bad = directory.path().join("tracks.txt");
    std::fs::copy(&path, &bad).unwrap();
    assert!(track_exchange::read(&bad).is_err());
    assert!(track_exchange::read(&directory.path().join("missing.json")).is_err());
}
