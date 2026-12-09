use super::*;
use crate::youtube::{DownloadedAudio, YoutubeEntry};
use std::{cell::RefCell, io::Write};

struct FakeYoutube {
    calls: RefCell<Vec<String>>,
    cancel_on: Option<&'static str>,
}

impl YoutubeSource for FakeYoutube {
    fn playlist(&self, _: &url::Url, _: &AtomicBool) -> Result<YoutubePlaylist> {
        Ok(YoutubePlaylist {
            title: "  Моя подборка  ".into(),
            entries: [Some("first"), Some("private"), None, Some("last")]
                .into_iter()
                .enumerate()
                .map(|(index, id)| YoutubeEntry {
                    title: format!("Entry {index}"),
                    url: id.map(|id| {
                        url::Url::parse(&format!("https://youtube.com/watch?v={id}")).unwrap()
                    }),
                    ..Default::default()
                })
                .collect(),
        })
    }
    fn track(
        &self,
        url: &url::Url,
        staging: &Path,
        cancel: &AtomicBool,
    ) -> Result<DownloadedAudio> {
        let id = url
            .query_pairs()
            .find(|(key, _)| key == "v")
            .map(|(_, value)| value.into_owned())
            .unwrap_or_else(|| url.path().trim_start_matches('/').to_owned());
        self.calls.borrow_mut().push(id.clone());
        if self.cancel_on == Some(id.as_str()) {
            cancel.store(true, Ordering::Relaxed);
            anyhow::bail!("cancelled");
        }
        if id == "private" {
            anyhow::bail!("yt-dlp: Private video");
        }
        let path = staging.join("audio.wav");
        let mut file = fs::File::create(&path)?;
        file.write_all(b"RIFF")?;
        file.write_all(&16036u32.to_le_bytes())?;
        file.write_all(b"WAVEfmt ")?;
        file.write_all(&16u32.to_le_bytes())?;
        file.write_all(&1u16.to_le_bytes())?;
        file.write_all(&1u16.to_le_bytes())?;
        file.write_all(&8000u32.to_le_bytes())?;
        file.write_all(&16000u32.to_le_bytes())?;
        file.write_all(&2u16.to_le_bytes())?;
        file.write_all(&16u16.to_le_bytes())?;
        file.write_all(b"data")?;
        file.write_all(&16000u32.to_le_bytes())?;
        file.write_all(&vec![0; 16000])?;
        Ok(DownloadedAudio {
            path,
            info: DownloadInfo {
                title: Some(id),
                ..Default::default()
            },
        })
    }
}

fn fake(cancel_on: Option<&'static str>) -> FakeYoutube {
    FakeYoutube {
        calls: RefCell::new(vec![]),
        cancel_on,
    }
}

#[test]
fn remote_json_youtube_export_reads_metadata_without_downloading_or_changing_library() {
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path()).unwrap();
    let service = TrackService::new(db.clone());
    let source = fake(None);
    let list = service.tracks_json_youtube_with_source(
        &validate_youtube_url("https://youtube.com/playlist?list=PLtest").unwrap(), &source, &AtomicBool::new(false),
    ).unwrap();
    assert_eq!(list.document.playlists[0].name, "Моя подборка");
    assert_eq!(list.document.tracks.len(), 4);
    assert_eq!(list.unavailable, 1);
    assert_eq!(list.document.playlists[0].tracks, [0, 1, 2, 3]);
    assert!(source.calls.borrow().is_empty(), "metadata export downloaded audio");
    assert!(service.list_tracks().unwrap().is_empty());
    assert!(PlaylistService::new(db).list_playlists().unwrap().is_empty());
    assert_eq!(fs::read_dir(root.path().join("audio")).unwrap().count(), 0);
    let path = root.path().join("remote.json");
    crate::track_exchange::write(&list.document, &path).unwrap();
    assert_eq!(crate::track_exchange::read(&path).unwrap().document.tracks.len(), 4);
    let single = service.tracks_json_youtube_with_source(
        &validate_youtube_url("https://youtu.be/first").unwrap(), &source, &AtomicBool::new(false),
    ).unwrap();
    assert!(single.document.playlists.is_empty());
    assert_eq!(single.document.tracks.len(), 1);
    assert!(service.tracks_json_from_url("https://evil.example/playlist", None, &AtomicBool::new(false)).is_err());
    assert!(service.tracks_json_from_url("https://open.spotify.com/playlist/3g3ZXjjQgq3NGT8gI1QhqV", None, &AtomicBool::new(true)).is_err());
}

#[test]
fn json_export_shares_tracks_between_selected_playlists_and_keeps_local_metadata() {
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path()).unwrap();
    let service = TrackService::new(db.clone());
    let repo = TrackRepository::new(db.clone());
    let first = repo.insert(&NewTrack { title: "Local with no artist".into(), artist: String::new(),
        source_url: None, duration_ms: Some(1234), file_path: "audio/local.wav".into() }).unwrap();
    let second = repo.insert(&NewTrack { title: "Remote".into(), artist: "Artist".into(),
        source_url: Some("https://youtu.be/remote".into()), duration_ms: Some(2000), file_path: "audio/remote.wav".into() }).unwrap();
    let copy = repo.insert(&NewTrack { title: "Remote copy".into(), artist: "Artist".into(),
        source_url: Some("https://youtube.com/watch?v=remote".into()), duration_ms: Some(2000), file_path: "audio/copy.wav".into() }).unwrap();
    let lists = PlaylistService::new(db.clone());
    let one = lists.create_playlist("One").unwrap();
    let two = lists.create_playlist("Two").unwrap();
    for id in [second.id, first.id] { lists.add_track(one, id).unwrap(); }
    for id in [first.id, copy.id] { lists.add_track(two, id).unwrap(); }
    crate::favorites::FavoritesService::new(db.clone()).set(second.id, true).unwrap();
    crate::ignored::IgnoredTracksService::new(db).set(first.id, true).unwrap();
    let path = root.path().join("export.json");
    assert_eq!(service.export_tracks_json(Some(&[one, two]), &path).unwrap(), 2);
    let parsed = crate::track_exchange::read(&path).unwrap().document;
    assert_eq!(parsed.playlists[0].tracks, [0, 1]);
    assert_eq!(parsed.playlists[1].tracks, [1, 0]);
    assert!(parsed.tracks[0].favorite);
    assert!(parsed.tracks[1].ignored);
    assert_eq!(parsed.tracks[1].duration_ms, Some(1234));
    assert_eq!(parsed.tracks[1].created_at.as_deref(), Some(first.created_at.as_str()));
    let text = fs::read_to_string(&path).unwrap();
    assert!(!text.contains("file_path"));
    assert!(!text.contains("audio/local.wav"));
    assert!(service.export_tracks_json(Some(&[987654]), &path).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), text, "failed export overwrote the existing file");
    assert_eq!(service.export_tracks_json(Some(&[crate::favorites::FAVORITES_ID]), &path).unwrap(), 1);
}

#[test]
fn json_import_automatically_reuses_duplicates_and_restores_multiple_playlists() {
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path()).unwrap();
    let service = TrackService::new(db.clone());
    let source = fake(None);
    let staging = tempfile::tempdir().unwrap();
    let audio = source.track(&validate_youtube_url("https://youtu.be/first").unwrap(), staging.path(), &AtomicBool::new(false)).unwrap();
    let existing = service.import_download(&audio.path, "https://youtu.be/first", Some("Keep existing title".into()), Some("Original artist".into()), None).unwrap();
    // Distinct audio lets the fake's second track exercise actual insertion,
    // while the first and repeated URL exercise automatic duplicate reuse.
    let path = service.audio_path(&existing).unwrap();
    let mut bytes = fs::read(&path).unwrap();
    bytes[44] = 1;
    fs::write(path, bytes).unwrap();
    source.calls.borrow_mut().clear();
    let preview = crate::track_exchange::parse(serde_json::to_string(&serde_json::json!({
        "format":"shard", "version":1, "playlists":[{"name":"One", "tracks":[1,0]}, {"name":"Two", "tracks":[0,4]}],
        "tracks":[{"title":"Do not overwrite", "artist":"Imported", "source_url":"https://youtu.be/first"},
            {"title":"Новая песня", "artist":"Новый исполнитель", "source_url":"https://youtu.be/last", "favorite":true, "created_at":"2020-01-02 03:04:05"},
            {"title":"Private", "source_url":"https://youtu.be/private"},
            {"title":"Local", "source_url":null},
            {"title":"Новая песня", "artist":"Новый исполнитель", "source_url":"https://youtu.be/last"}]
    })).unwrap().as_bytes()).unwrap();
    let report = service.download_tracks_json_with_source(&preview.document, &source, &AtomicBool::new(false), |_| {},
        DownloadOptions::default(), &mut |_| panic!("JSON duplicates must not prompt")).unwrap();
    assert_eq!((report.tracks.len(), report.reused, report.failures.len()), (1, 2, 1));
    assert_eq!(source.calls.borrow().as_slice(), ["last", "private"]);
    let imported = &report.tracks[0];
    assert_eq!(imported.title, "Новая песня");
    assert_eq!(imported.artist, "Новый исполнитель");
    assert_eq!(imported.created_at, "2020-01-02 03:04:05");
    assert!(crate::favorites::FavoritesService::new(db.clone()).ids().unwrap().contains(&imported.id));
    assert_eq!(service.repository.get(existing.id).unwrap().title, "Keep existing title");
    let lists = PlaylistService::new(db);
    let ids = lists.list_playlists().unwrap();
    assert_eq!(ids.len(), 2);
    assert_eq!(lists.list_playlist_tracks(ids[0].id).unwrap().iter().map(|t| t.id).collect::<Vec<_>>(), [imported.id, existing.id]);
    assert_eq!(lists.list_playlist_tracks(ids[1].id).unwrap().iter().map(|t| t.id).collect::<Vec<_>>(), [existing.id, imported.id]);
}

#[test]
fn json_import_cancellation_keeps_completed_tracks_and_playlist_prefix() {
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path()).unwrap();
    let service = TrackService::new(db.clone());
    let preview = crate::track_exchange::parse(br#"{"format":"shard","version":1,
        "playlists":[{"name":"Cancelled","tracks":[0,1]}],
        "tracks":[{"title":"First","source_url":"https://youtu.be/first","ignored":true},
            {"title":"Last","source_url":"https://youtu.be/last"}]}"#).unwrap();
    let report = service.download_tracks_json_with_source(&preview.document, &fake(Some("last")), &AtomicBool::new(false), |_| {},
        DownloadOptions::default(), &mut |_| panic!("unexpected prompt")).unwrap();
    assert!(report.cancelled);
    assert_eq!(report.tracks.len(), 1);
    assert!(crate::ignored::IgnoredTracksService::new(db.clone()).ids().unwrap().contains(&report.tracks[0].id));
    assert_eq!(PlaylistService::new(db).list_playlist_tracks(report.playlist_id.unwrap()).unwrap().len(), 1);
}

#[test]
fn playlist_import_continues_after_failures_and_persists_original_order() {
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path()).unwrap();
    let service = TrackService::new(db.clone());
    let source = fake(None);
    let mut progress = vec![];
    let report = service
        .download_youtube_with_source(
            &validate_youtube_url("https://youtube.com/watch?v=last&list=PLtest").unwrap(),
            &source,
            &AtomicBool::new(false),
            |event| progress.push(event),
        )
        .unwrap();
    assert_eq!(
        source.calls.borrow().as_slice(),
        ["first", "private", "last"]
    );
    assert_eq!(report.total, 4);
    assert_eq!(report.tracks.len(), 2);
    assert_eq!(report.failures.len(), 2);
    assert!(report.error_details().unwrap().contains("Private video"));
    assert!(!report.cancelled);
    let final_progress = progress.last().unwrap();
    assert_eq!((final_progress.completed, final_progress.total), (4, 4));
    assert_eq!(
        fs::read_dir(root.path().join("staging")).unwrap().count(),
        0
    );
    drop(service);
    let reopened = Database::open(root.path()).unwrap();
    let lists = PlaylistService::new(reopened.clone());
    assert_eq!(lists.list_playlists().unwrap()[0].name, "Моя подборка");
    let playlist_tracks = lists
        .list_playlist_tracks(report.playlist_id.unwrap())
        .unwrap();
    assert_eq!(
        playlist_tracks
            .iter()
            .map(|t| t.title.as_str())
            .collect::<Vec<_>>(),
        ["first", "last"]
    );
    assert_eq!(TrackService::new(reopened).list_tracks().unwrap().len(), 2);
}

#[test]
fn cancellation_keeps_completed_tracks_and_does_not_start_remaining_downloads() {
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path()).unwrap();
    let service = TrackService::new(db.clone());
    let source = fake(Some("private"));
    let report = service
        .download_youtube_with_source(
            &validate_youtube_url("https://youtube.com/playlist?list=PLtest").unwrap(),
            &source,
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap();
    assert!(report.cancelled);
    assert_eq!(report.tracks.len(), 1);
    assert!(report.failures.is_empty());
    assert_eq!(source.calls.borrow().as_slice(), ["first", "private"]);
    assert_eq!(
        PlaylistService::new(db)
            .list_playlist_tracks(report.playlist_id.unwrap())
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        fs::read_dir(root.path().join("staging")).unwrap().count(),
        0
    );
}

#[test]
fn a_single_video_does_not_create_a_local_playlist() {
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path()).unwrap();
    let service = TrackService::new(db.clone());
    let report = service
        .download_youtube_with_source(
            &validate_youtube_url("https://youtube.com/watch?v=first").unwrap(),
            &fake(None),
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap();
    assert_eq!(report.tracks.len(), 1);
    assert_eq!(report.total, 1);
    assert!(report.playlist_id.is_none());
    assert!(
        PlaylistService::new(db)
            .list_playlists()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn cancellation_before_start_leaves_no_empty_playlist() {
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path()).unwrap();
    let service = TrackService::new(db.clone());
    let source = fake(None);
    let report = service
        .download_youtube_with_source(
            &validate_youtube_url("https://youtube.com/playlist?list=PLtest").unwrap(),
            &source,
            &AtomicBool::new(true),
            |_| {},
        )
        .unwrap();
    assert!(report.cancelled);
    assert!(source.calls.borrow().is_empty());
    assert!(
        PlaylistService::new(db)
            .list_playlists()
            .unwrap()
            .is_empty()
    );
}

fn download_entry(id: &str, title: &str, artist: &str, duration_ms: Option<i64>) -> YoutubeEntry {
    YoutubeEntry {
        title: title.into(),
        artist: artist.into(),
        duration_ms,
        url: Some(validate_youtube_url(&format!("https://youtube.com/watch?v={id}")).unwrap()),
    }
}

fn seed_download(service: &TrackService, source: &FakeYoutube, id: &str) -> Track {
    let staging = tempfile::tempdir_in(service.db.root().join("staging")).unwrap();
    let url = validate_youtube_url(&format!("https://youtube.com/watch?v={id}")).unwrap();
    let audio = source
        .track(&url, staging.path(), &AtomicBool::new(false))
        .unwrap();
    service
        .import_file(&audio.path, Some(url.to_string()), Some(audio.info))
        .unwrap()
}

#[test]
fn search_album_creates_named_collection_with_order_and_reused_tracks() {
    use crate::youtube::search::{CollectionDownload, ResultKind, SearchResult};
    for reuse in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let db = Database::open(root.path()).unwrap();
        let service = TrackService::new(db.clone());
        let source = fake(None);
        let mut existing = Vec::new();
        if reuse {
            for id in ["last", "first"] {
                let track = seed_download(&service, &source, id);
                let cover = crate::artwork::track_path(root.path(), &track);
                fs::create_dir_all(cover.parent().unwrap()).unwrap();
                image::RgbImage::from_pixel(8, 8, image::Rgb([20, 80, 160]))
                    .save(cover)
                    .unwrap();
                existing.push(track.id);
            }
        }
        source.calls.borrow_mut().clear();
        let result = |id: &str, title: &str, kind| SearchResult {
            id: id.into(),
            title: title.into(),
            artist: "Artist".into(),
            url: format!("https://youtube.com/watch?v={id}"),
            thumbnail: None,
            duration_ms: None,
            play_count: None,
            kind,
        };
        let mut album = result("MPREalbum", "  Найденный альбом  ", ResultKind::Album);
        album.url = "https://music.youtube.com/browse/MPREalbum".into();
        let download = CollectionDownload {
            collection: album,
            tracks: ["last", "private", "first"]
                .into_iter()
                .map(|id| result(id, id, ResultKind::Track))
                .collect(),
        };
        let report = service
            .download_search_collection_with_source(
                &download,
                &source,
                &AtomicBool::new(false),
                |_| {},
                DownloadOptions {
                    warn_duplicates: false,
                    ignore_duplicates: reuse,
                    ..Default::default()
                },
                &mut |_| panic!("Warnings disabled"),
            )
            .unwrap();
        assert_eq!(report.total, 3);
        assert_eq!(report.failures.len(), 1);
        assert_eq!(report.reused, if reuse { 2 } else { 0 });
        assert_eq!(report.tracks.len(), if reuse { 0 } else { 2 });
        let id = report
            .playlist_id
            .expect("Download all must create a collection");
        let lists = PlaylistService::new(db.clone());
        let playlist = lists
            .list_playlists()
            .unwrap()
            .into_iter()
            .find(|p| p.id == id)
            .unwrap();
        assert_eq!(playlist.name, "Найденный альбом");
        let tracks = lists.list_playlist_tracks(id).unwrap();
        assert_eq!(
            tracks.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(),
            ["last", "first"]
        );
        assert_eq!(service.list_tracks().unwrap().len(), 2);
        if reuse {
            assert_eq!(tracks.iter().map(|t| t.id).collect::<Vec<_>>(), existing);
            assert_eq!(source.calls.borrow().as_slice(), ["private"]);
            assert!(
                root.path()
                    .join(playlist.cover_path.expect("Reuse the track artwork"))
                    .is_file()
            );
        } else {
            assert_eq!(
                source.calls.borrow().as_slice(),
                ["last", "private", "first"]
            );
        }
    }
}

#[test]
fn download_duplicate_review_reuses_library_and_honors_individual_choices() {
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path()).unwrap();
    let service = TrackService::new(db.clone());
    let source = fake(None);
    let first = seed_download(&service, &source, "first");
    seed_download(&service, &source, "last");
    source.calls.borrow_mut().clear();
    let mut reviews = 0;
    let report = service
        .download_entries(
            DownloadBatch {
                playlist: YoutubePlaylist {
                    title: "Duplicates".into(),
                    entries: vec![
                        download_entry("first", "First", "Artist", None),
                        download_entry("last", "Last", "Artist", None),
                    ],
                },
                is_playlist: true,
            },
            &source,
            &AtomicBool::new(false),
            |_| {},
            DownloadOptions::default(),
            &mut |duplicates| {
                reviews += 1;
                assert!(
                    source.calls.borrow().is_empty(),
                    "review happens before downloading audio"
                );
                assert_eq!(duplicates.len(), 2);
                assert!(
                    duplicates
                        .iter()
                        .all(|d| d.kind == DuplicateKind::SameSource)
                );
                Ok(vec![
                    DuplicateDecision {
                        index: 0,
                        copy: false,
                    },
                    DuplicateDecision {
                        index: 1,
                        copy: true,
                    },
                ])
            },
        )
        .unwrap();
    assert_eq!(reviews, 1);
    assert_eq!(source.calls.borrow().as_slice(), ["last"]);
    assert_eq!((report.tracks.len(), report.reused), (1, 1));
    assert!(report.failures.is_empty());
    assert_eq!(service.list_tracks().unwrap().len(), 3);
    let tracks = PlaylistService::new(db)
        .list_playlist_tracks(report.playlist_id.unwrap())
        .unwrap();
    assert_eq!(
        tracks.iter().map(|t| t.id).collect::<Vec<_>>(),
        [first.id, report.tracks[0].id]
    );
}

#[test]
fn download_repeated_sources_follow_both_automatic_policies_without_prompting() {
    for ignore_duplicates in [true, false] {
        let root = tempfile::tempdir().unwrap();
        let db = Database::open(root.path()).unwrap();
        let service = TrackService::new(db.clone());
        let source = fake(None);
        let mut repeated = download_entry("first", "Repeated", "", None);
        repeated.url = Some(validate_youtube_url("https://youtu.be/first?t=10").unwrap());
        let report = service
            .download_entries(
                DownloadBatch {
                    playlist: YoutubePlaylist {
                        title: "Repeated entries".into(),
                        entries: vec![
                            download_entry("first", "First", "", None),
                            repeated,
                            download_entry("first", "Again", "", None),
                        ],
                    },
                    is_playlist: true,
                },
                &source,
                &AtomicBool::new(false),
                |_| {},
                DownloadOptions {
                    warn_duplicates: false,
                    ignore_duplicates,
                    ..Default::default()
                },
                &mut |_| panic!("warnings are disabled"),
            )
            .unwrap();
        let expected = if ignore_duplicates { 1 } else { 3 };
        assert_eq!(source.calls.borrow().len(), expected);
        assert_eq!(report.tracks.len(), expected);
        assert_eq!(report.reused, 3 - expected);
        assert!(report.failures.is_empty());
        assert_eq!(service.list_tracks().unwrap().len(), expected);
        assert_eq!(
            PlaylistService::new(db)
                .list_playlist_tracks(report.playlist_id.unwrap())
                .unwrap()
                .len(),
            expected
        );
    }
}

#[test]
fn download_metadata_matches_reuse_local_imports_before_downloading() {
    let root = tempfile::tempdir().unwrap();
    let service = TrackService::new(Database::open(root.path()).unwrap());
    let source = fake(None);
    let track = seed_download(&service, &source, "original");
    service
        .update_metadata(track.id, "  Song ", "ARTIST")
        .unwrap();
    source.calls.borrow_mut().clear();
    let report = service
        .download_entries(
            DownloadBatch {
                playlist: YoutubePlaylist {
                    title: String::new(),
                    entries: vec![download_entry("other", "song", "artist", Some(3000))],
                },
                is_playlist: false,
            },
            &source,
            &AtomicBool::new(false),
            |_| {},
            DownloadOptions::default(),
            &mut |duplicates| {
                assert_eq!(duplicates.len(), 1);
                assert_eq!(duplicates[0].kind, DuplicateKind::SimilarMetadata);
                Ok(vec![DuplicateDecision {
                    index: 0,
                    copy: false,
                }])
            },
        )
        .unwrap();
    assert!(source.calls.borrow().is_empty());
    assert_eq!((report.tracks.len(), report.reused), (0, 1));
    assert!(report.playlist_id.is_none());
}

#[test]
fn cancelling_download_duplicate_review_does_not_create_a_playlist_or_audio() {
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path()).unwrap();
    let service = TrackService::new(db.clone());
    let source = fake(None);
    seed_download(&service, &source, "first");
    source.calls.borrow_mut().clear();
    let cancel = AtomicBool::new(false);
    let report = service
        .download_entries(
            DownloadBatch {
                playlist: YoutubePlaylist {
                    title: "Cancelled".into(),
                    entries: vec![download_entry("first", "First", "", None)],
                },
                is_playlist: true,
            },
            &source,
            &cancel,
            |_| {},
            DownloadOptions::default(),
            &mut |_| {
                cancel.store(true, Ordering::Relaxed);
                anyhow::bail!("cancelled review")
            },
        )
        .unwrap();
    assert!(report.cancelled);
    assert!(report.failures.is_empty());
    assert!(source.calls.borrow().is_empty());
    assert_eq!(service.list_tracks().unwrap().len(), 1);
    assert!(
        PlaylistService::new(db)
            .list_playlists()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn download_identical_file_is_reviewed_before_import_and_staging_is_cleaned() {
    let root = tempfile::tempdir().unwrap();
    let service = TrackService::new(Database::open(root.path()).unwrap());
    let source = fake(None);
    seed_download(&service, &source, "original");
    source.calls.borrow_mut().clear();
    let report = service
        .download_entries(
            DownloadBatch {
                playlist: YoutubePlaylist {
                    title: String::new(),
                    entries: vec![download_entry("different", "Different", "", None)],
                },
                is_playlist: false,
            },
            &source,
            &AtomicBool::new(false),
            |_| {},
            DownloadOptions::default(),
            &mut |duplicates| {
                assert_eq!(source.calls.borrow().as_slice(), ["different"]);
                assert_eq!(duplicates.len(), 1);
                assert_eq!(duplicates[0].kind, DuplicateKind::IdenticalFile);
                Ok(vec![DuplicateDecision {
                    index: 0,
                    copy: false,
                }])
            },
        )
        .unwrap();
    assert_eq!((report.tracks.len(), report.reused), (0, 1));
    assert!(report.failures.is_empty());
    assert_eq!(service.list_tracks().unwrap().len(), 1);
    assert_eq!(
        fs::read_dir(root.path().join("staging")).unwrap().count(),
        0
    );
    assert!(report.message().contains('1'));
}

#[test]
fn download_failed_earlier_match_falls_back_to_downloading_the_later_entry() {
    let root = tempfile::tempdir().unwrap();
    let service = TrackService::new(Database::open(root.path()).unwrap());
    let source = fake(None);
    let report = service
        .download_entries(
            DownloadBatch {
                playlist: YoutubePlaylist {
                    title: "Fallback".into(),
                    entries: vec![
                        download_entry("private", "Song", "Artist", Some(1000)),
                        download_entry("first", "Song", "Artist", Some(1000)),
                    ],
                },
                is_playlist: true,
            },
            &source,
            &AtomicBool::new(false),
            |_| {},
            DownloadOptions {
                warn_duplicates: false,
                ignore_duplicates: true,
                ..Default::default()
            },
            &mut |_| unreachable!(),
        )
        .unwrap();
    assert_eq!(source.calls.borrow().as_slice(), ["private", "first"]);
    assert_eq!(
        (report.tracks.len(), report.reused, report.failures.len()),
        (1, 0, 1)
    );
}

#[test]
fn download_does_not_reuse_missing_audio_or_accept_incomplete_decisions() {
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path()).unwrap();
    let service = TrackService::new(db.clone());
    let source = fake(None);
    let missing = seed_download(&service, &source, "first");
    fs::remove_file(service.audio_path(&missing).unwrap()).unwrap();
    let report = service
        .download_entries(
            DownloadBatch {
                playlist: YoutubePlaylist {
                    title: String::new(),
                    entries: vec![download_entry("first", "First", "", None)],
                },
                is_playlist: false,
            },
            &source,
            &AtomicBool::new(false),
            |_| {},
            DownloadOptions {
                warn_duplicates: false,
                ignore_duplicates: true,
                ..Default::default()
            },
            &mut |_| unreachable!(),
        )
        .unwrap();
    assert_eq!((report.tracks.len(), report.reused), (1, 0));
    assert!(service.audio_path(&report.tracks[0]).unwrap().is_file());
    source.calls.borrow_mut().clear();
    assert!(
        service
            .download_entries(
                DownloadBatch {
                    playlist: YoutubePlaylist {
                        title: "Invalid decision".into(),
                        entries: vec![download_entry("first", "First", "", None)],
                    },
                    is_playlist: true
                },
                &source,
                &AtomicBool::new(false),
                |_| {},
                DownloadOptions::default(),
                &mut |_| Ok(vec![])
            )
            .is_err()
    );
    assert!(source.calls.borrow().is_empty());
    assert!(
        PlaylistService::new(db)
            .list_playlists()
            .unwrap()
            .is_empty()
    );
}
