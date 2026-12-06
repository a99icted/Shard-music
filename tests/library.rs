use shard::{
    db::Database,
    models::NewTrack,
    repositories::{PlaylistRepository, TrackRepository},
    services::{PlaylistService, TrackService, validate_youtube_url},
};
use std::{fs, io::Write, path::Path};

fn wav(path: &Path) {
    let samples = 8_000u32;
    let data_size = samples * 2;
    let mut file = fs::File::create(path).unwrap();
    file.write_all(b"RIFF").unwrap();
    file.write_all(&(36 + data_size).to_le_bytes()).unwrap();
    file.write_all(b"WAVEfmt ").unwrap();
    file.write_all(&16u32.to_le_bytes()).unwrap();
    file.write_all(&1u16.to_le_bytes()).unwrap();
    file.write_all(&1u16.to_le_bytes()).unwrap();
    file.write_all(&8_000u32.to_le_bytes()).unwrap();
    file.write_all(&16_000u32.to_le_bytes()).unwrap();
    file.write_all(&2u16.to_le_bytes()).unwrap();
    file.write_all(&16u16.to_le_bytes()).unwrap();
    file.write_all(b"data").unwrap();
    file.write_all(&data_size.to_le_bytes()).unwrap();
    file.write_all(&vec![0; data_size as usize]).unwrap();
}

#[test]
fn track_check_removes_only_missing_entries_and_their_memberships() {
    use shard::{favorites::FavoritesService, ignored::IgnoredTracksService};
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path()).unwrap();
    let source = root.path().join("source.wav");
    wav(&source);
    let service = TrackService::new(db.clone());
    let kept = service.import_local(&source).unwrap();
    let missing = service.import_local(&source).unwrap();
    let lists = PlaylistService::new(db.clone());
    let playlist = lists.create_playlist("Keep playlist").unwrap();
    lists.add_track(playlist, kept.id).unwrap();
    lists.add_track(playlist, missing.id).unwrap();
    let favorites = FavoritesService::new(db.clone());
    favorites.set(missing.id, true).unwrap();
    let ignored = IgnoredTracksService::new(db.clone());
    ignored.set(missing.id, true).unwrap();
    // Another missing track exercises favorite cleanup independently of ignore.
    let favorite = service.import_local(&source).unwrap();
    favorites.set(favorite.id, true).unwrap();
    let kept_path = service.audio_path(&kept).unwrap();
    let bytes = fs::read(&kept_path).unwrap();
    let orphan = root.path().join("audio/orphan.wav");
    fs::copy(&source, &orphan).unwrap();
    fs::remove_file(service.audio_path(&missing).unwrap()).unwrap();
    fs::remove_file(service.audio_path(&favorite).unwrap()).unwrap();

    let report = service.check_tracks().unwrap();
    assert_eq!(report.checked, 3);
    assert_eq!(report.removed_ids, [favorite.id, missing.id]);
    assert_eq!(
        service.list_tracks().unwrap().as_slice(),
        std::slice::from_ref(&kept)
    );
    assert_eq!(lists.list_playlist_tracks(playlist).unwrap(), [kept]);
    assert_eq!(lists.list_playlists().unwrap()[0].track_count, 1);
    assert!(favorites.ids().unwrap().is_empty());
    assert!(ignored.ids().unwrap().is_empty());
    assert_eq!(fs::read(kept_path).unwrap(), bytes);
    assert!(source.is_file());
    assert!(orphan.is_file());
    let again = service.check_tracks().unwrap();
    assert_eq!(again.checked, 1);
    assert!(again.removed_ids.is_empty());
}

#[test]
fn track_check_rolls_back_all_deletions_on_database_failure() {
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path()).unwrap();
    let source = root.path().join("source.wav");
    wav(&source);
    let service = TrackService::new(db.clone());
    let first = service.import_local(&source).unwrap();
    let second = service.import_local(&source).unwrap();
    for track in [&first, &second] {
        fs::remove_file(service.audio_path(track).unwrap()).unwrap();
    }
    // Newest IDs are scanned first; fail after one successful DELETE.
    db.connect().unwrap().execute_batch(&format!(
        "CREATE TRIGGER reject_check BEFORE DELETE ON tracks WHEN OLD.id={} BEGIN SELECT RAISE(ABORT, 'check failure'); END;",
        first.id
    )).unwrap();
    assert!(
        service
            .check_tracks()
            .unwrap_err()
            .to_string()
            .contains("check failure")
    );
    assert_eq!(service.list_tracks().unwrap(), [second, first]);
}

#[test]
fn track_check_does_not_treat_invalid_paths_as_missing_files() {
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path()).unwrap();
    let source = root.path().join("source.wav");
    wav(&source);
    let service = TrackService::new(db.clone());
    let invalid = service.import_local(&source).unwrap();
    let missing = service.import_local(&source).unwrap();
    let invalid_path = service.audio_path(&invalid).unwrap();
    fs::remove_file(&invalid_path).unwrap();
    fs::create_dir(&invalid_path).unwrap();
    fs::remove_file(service.audio_path(&missing).unwrap()).unwrap();
    assert!(service.check_tracks().is_err());
    assert_eq!(service.list_tracks().unwrap(), [missing, invalid]);
    assert!(invalid_path.is_dir());
}

#[test]
fn ignored_tracks_persist_keep_library_and_playlists_but_remove_favorites() {
    use shard::{favorites::FavoritesService, ignored::IgnoredTracksService};
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path()).unwrap();
    let source = root.path().join("ignored.wav");
    wav(&source);
    let tracks = TrackService::new(db.clone());
    let first = tracks.import_local(&source).unwrap();
    let second = tracks.import_local(&source).unwrap();
    let playlists = PlaylistService::new(db.clone());
    let playlist = playlists.create_playlist("Keep membership").unwrap();
    playlists.add_track(playlist, first.id).unwrap();
    FavoritesService::new(db.clone())
        .set(first.id, true)
        .unwrap();
    let ignored = IgnoredTracksService::new(db.clone());
    let conn = db.connect().unwrap();
    conn.execute_batch("CREATE TRIGGER reject_unfavorite BEFORE DELETE ON favorites BEGIN SELECT RAISE(ABORT, 'test refusal'); END;").unwrap();
    assert!(ignored.set(first.id, true).is_err());
    assert!(ignored.ids().unwrap().is_empty());
    assert!(FavoritesService::new(db).ids().unwrap().contains(&first.id));
    conn.execute_batch("DROP TRIGGER reject_unfavorite")
        .unwrap();
    assert!(ignored.set(first.id, true).unwrap());
    assert!(!ignored.set(first.id, true).unwrap());
    assert!(ignored.set(-100, true).is_err());
    let reopened = Database::open(root.path()).unwrap();
    let ignored = IgnoredTracksService::new(reopened.clone());
    assert_eq!(
        ignored.ids().unwrap(),
        std::collections::HashSet::from([first.id])
    );
    assert_eq!(
        tracks.list_tracks().unwrap(),
        [second.clone(), first.clone()]
    );
    assert_eq!(
        playlists.list_playlist_tracks(playlist).unwrap().as_slice(),
        std::slice::from_ref(&first)
    );
    assert!(
        !FavoritesService::new(reopened.clone())
            .ids()
            .unwrap()
            .contains(&first.id)
    );
    assert!(tracks.audio_path(&first).unwrap().is_file());
    assert!(ignored.set(first.id, false).unwrap());
    assert!(ignored.ids().unwrap().is_empty());
    assert!(FavoritesService::new(reopened).ids().unwrap().is_empty());
    ignored.set(first.id, true).unwrap();
    tracks.delete_track(first.id).unwrap();
    assert!(ignored.ids().unwrap().is_empty());
    assert_eq!(tracks.list_tracks().unwrap(), [second]);
}

#[test]
fn favorites_are_global_persistent_and_independent_of_playlist_membership() {
    use shard::favorites::{FAVORITES_ID, FavoritesService};
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path()).unwrap();
    let source = root.path().join("favorite.wav");
    wav(&source);
    let service = TrackService::new(db.clone());
    let track = service.import_local(&source).unwrap();
    let lists = PlaylistService::new(db.clone());
    let a = lists.create_playlist("A").unwrap();
    let b = lists.create_playlist("B").unwrap();
    lists.add_track(a, track.id).unwrap();
    lists.add_track(b, track.id).unwrap();
    assert!(lists.add_track(FAVORITES_ID, track.id).unwrap());
    assert!(!lists.add_track(FAVORITES_ID, track.id).unwrap());
    lists.remove_track(a, track.id).unwrap();
    let db = Database::open(root.path()).unwrap();
    let favorites = FavoritesService::new(db.clone());
    assert!(favorites.ids().unwrap().contains(&track.id));
    assert_eq!(
        favorites.tracks().unwrap().as_slice(),
        std::slice::from_ref(&track)
    );
    assert_eq!(favorites.playlist().unwrap().track_count, 1);
    assert_eq!(
        lists.list_playlist_tracks(b).unwrap().as_slice(),
        std::slice::from_ref(&track)
    );
    assert!(lists.delete_playlist(FAVORITES_ID).is_err());
    assert!(lists.rename_playlist(FAVORITES_ID, "Other").is_err());
    lists.remove_track(FAVORITES_ID, track.id).unwrap();
    assert!(favorites.ids().unwrap().is_empty());
    assert_eq!(
        lists.list_playlist_tracks(b).unwrap().as_slice(),
        std::slice::from_ref(&track)
    );
    favorites.set(track.id, true).unwrap();
    service.delete_track(track.id).unwrap();
    assert!(favorites.ids().unwrap().is_empty());
}

#[test]
fn metadata_edits_survive_restart_and_preserve_audio_and_membership() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("library");
    let source = dir.path().join("original.wav");
    wav(&source);
    let db = Database::open(&root).unwrap();
    let tracks = TrackService::new(db.clone());
    let lists = PlaylistService::new(db.clone());
    let track = tracks.import_local(&source).unwrap();
    let playlist = lists.create_playlist("Before").unwrap();
    lists.add_track(playlist, track.id).unwrap();
    let bytes = fs::read(tracks.audio_path(&track).unwrap()).unwrap();
    assert!(tracks.update_metadata(track.id, "  ", "Artist").is_err());
    assert!(
        tracks
            .update_metadata(track.id, &"a".repeat(501), "Artist")
            .is_err()
    );
    assert!(lists.rename_playlist(playlist, " ").is_err());
    assert!(lists.rename_playlist(playlist, &"a".repeat(101)).is_err());
    assert!(lists.rename_playlist(-1, "Missing").is_err());
    assert!(tracks.update_metadata(-1, "Missing", "").is_err());
    tracks
        .update_metadata(track.id, "  Новое название 🎵  ", "  New artist  ")
        .unwrap();
    lists.rename_playlist(playlist, "  New name  ").unwrap();
    let reopened = Database::open(&root).unwrap();
    let actual = PlaylistService::new(reopened.clone())
        .list_playlist_tracks(playlist)
        .unwrap();
    assert_eq!(actual.len(), 1);
    assert_eq!(actual[0].id, track.id);
    assert_eq!(actual[0].title, "Новое название 🎵");
    assert_eq!(actual[0].artist, "New artist");
    assert_eq!(actual[0].file_path, track.file_path);
    assert_eq!(actual[0].duration_ms, track.duration_ms);
    assert_eq!(
        PlaylistService::new(reopened).list_playlists().unwrap()[0].name,
        "New name"
    );
    assert_eq!(fs::read(tracks.audio_path(&track).unwrap()).unwrap(), bytes);
}

#[test]
fn imported_audio_and_playlist_survive_restart_in_insertion_order() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("app");
    let source = dir.path().join("Первый трек.wav");
    wav(&source);
    let db = Database::open(&root).unwrap();
    let tracks = TrackService::new(db.clone());
    let first = tracks.import_local(&source).unwrap();
    let second = tracks.import_local(&source).unwrap();
    let third = tracks.import_local(&source).unwrap();
    assert_eq!(first.title, "Первый трек");
    assert_eq!(first.duration_ms, Some(1000));
    assert!(!Path::new(&first.file_path).is_absolute());
    assert_eq!(
        fs::read(tracks.audio_path(&first).unwrap()).unwrap(),
        fs::read(&source).unwrap()
    );
    let lists = PlaylistService::new(db);
    let playlist = lists.create_playlist("  Дорога  ").unwrap();
    let another = lists.create_playlist("Работа").unwrap();
    assert!(lists.add_track(playlist, second.id).unwrap());
    assert!(lists.add_track(playlist, first.id).unwrap());
    assert!(!lists.add_track(playlist, first.id).unwrap());
    assert!(lists.add_track(another, first.id).unwrap());
    drop(lists);
    drop(tracks);
    fs::remove_file(source).unwrap(); // playback must not depend on the original file
    let db = Database::open(&root).unwrap();
    let tracks = TrackService::new(db.clone());
    let lists = PlaylistService::new(db);
    assert_eq!(tracks.list_tracks().unwrap().len(), 3);
    let actual = lists.list_playlist_tracks(playlist).unwrap();
    assert_eq!(
        actual.iter().map(|t| t.id).collect::<Vec<_>>(),
        [second.id, first.id]
    );
    assert!(!actual.iter().any(|t| t.id == third.id));
    assert!(tracks.audio_path(&first).unwrap().is_file());
    let all = lists.list_playlists().unwrap();
    assert_eq!(all[0].name, "Дорога");
    assert_eq!(all[0].track_count, 2);
    assert_eq!(all[0].duration_ms, 2000);
    assert_eq!(all[1].duration_ms, 1000);
    assert_eq!(lists.list_playlist_tracks(another).unwrap().len(), 1);
}

#[test]
fn schema_enforces_foreign_keys_positions_uniqueness_and_cascades() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path()).unwrap();
    let tracks = TrackRepository::new(db.clone());
    let entry = NewTrack {
        title: "test".into(),
        artist: "".into(),
        source_url: None,
        file_path: "audio/test.wav".into(),
        duration_ms: None,
    };
    let track = tracks.insert(&entry).unwrap();
    assert!(tracks.insert(&entry).is_err());
    let playlists = PlaylistRepository::new(db.clone());
    let id = playlists.create("Test").unwrap();
    assert!(playlists.add_track(id, 999).is_err());
    assert!(playlists.add_track(999, track.id).is_err());
    playlists.add_track(id, track.id).unwrap();
    let conn = db.connect().unwrap();
    assert!(
        conn.execute(
            "INSERT INTO playlist_tracks VALUES (?1, ?2, -1)",
            [id, track.id]
        )
        .is_err()
    );
    let other = tracks
        .insert(&NewTrack {
            file_path: "audio/other.wav".into(),
            ..entry
        })
        .unwrap();
    assert!(
        conn.execute(
            "INSERT INTO playlist_tracks VALUES (?1, ?2, 0)",
            [id, other.id]
        )
        .is_err()
    );
    let flag: i64 = conn
        .pragma_query_value(None, "foreign_keys", |r| r.get(0))
        .unwrap();
    assert_eq!(flag, 1);
    conn.execute("DELETE FROM tracks WHERE id=?1", [track.id])
        .unwrap();
    assert!(playlists.list_playlist_tracks(id).unwrap().is_empty());
    playlists.add_track(id, other.id).unwrap();
    conn.execute("DELETE FROM playlists WHERE id=?1", [id])
        .unwrap();
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM playlist_tracks", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 0);
}

#[test]
fn invalid_import_does_not_leave_files_or_rows() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("app")).unwrap();
    let service = TrackService::new(db.clone());
    let invalid = dir.path().join("broken.mp3");
    fs::write(&invalid, b"not audio").unwrap();
    assert!(service.import_local(&invalid).is_err());
    assert!(
        service
            .import_local(&dir.path().join("missing.wav"))
            .is_err()
    );
    assert!(service.list_tracks().unwrap().is_empty());
    assert_eq!(fs::read_dir(db.root().join("audio")).unwrap().count(), 0);
    assert_eq!(fs::read_dir(db.root().join("staging")).unwrap().count(), 0);
}

#[test]
fn failed_database_write_removes_the_imported_copy() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("app")).unwrap();
    db.connect().unwrap().execute_batch("CREATE TRIGGER reject_import BEFORE INSERT ON tracks BEGIN SELECT RAISE(ABORT, 'simulated disk/database failure'); END;").unwrap();
    let source = dir.path().join("valid.wav");
    wav(&source);
    let service = TrackService::new(db.clone());
    assert!(service.import_local(&source).is_err());
    assert!(source.exists());
    assert!(service.list_tracks().unwrap().is_empty());
    assert_eq!(fs::read_dir(db.root().join("audio")).unwrap().count(), 0);
    assert_eq!(fs::read_dir(db.root().join("staging")).unwrap().count(), 0);
}

#[test]
fn validates_names_and_youtube_urls() {
    let dir = tempfile::tempdir().unwrap();
    let service = PlaylistService::new(Database::open(dir.path()).unwrap());
    assert!(service.create_playlist("  ").is_err());
    assert!(service.create_playlist(&"я".repeat(101)).is_err());
    for url in [
        "https://youtu.be/abc",
        "https://www.youtube.com/watch?v=abc",
        "https://music.youtube.com/watch?v=abc",
    ] {
        assert!(validate_youtube_url(url).is_ok());
    }
    for url in [
        "file:///etc/passwd",
        "http://youtu.be/abc",
        "https://youtube.com.evil.test/watch?v=x",
        "https://evil.test",
        "--exec=calc",
        "https://youtube.com/",
        "https://user@youtube.com/watch?v=x",
    ] {
        assert!(validate_youtube_url(url).is_err());
    }
}

#[test]
fn concurrent_appends_keep_a_unique_contiguous_order() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path()).unwrap();
    let tracks = TrackRepository::new(db.clone());
    let playlists = PlaylistRepository::new(db.clone());
    let id = playlists.create("Parallel").unwrap();
    let handles: Vec<_> = (0..8)
        .map(|n| {
            let track = tracks
                .insert(&NewTrack {
                    title: format!("{n}"),
                    artist: String::new(),
                    source_url: None,
                    file_path: format!("audio/{n}.wav"),
                    duration_ms: None,
                })
                .unwrap();
            let repository = playlists.clone();
            std::thread::spawn(move || repository.add_track(id, track.id).unwrap())
        })
        .collect();
    for handle in handles {
        assert!(handle.join().unwrap());
    }
    let conn = db.connect().unwrap();
    let mut query = conn
        .prepare("SELECT position FROM playlist_tracks ORDER BY position")
        .unwrap();
    let positions = query
        .query_map([], |r| r.get::<_, i64>(0))
        .unwrap()
        .collect::<rusqlite::Result<Vec<_>>>()
        .unwrap();
    assert_eq!(positions, (0..8).collect::<Vec<_>>());
}

#[test]
fn removing_from_one_playlist_preserves_audio_and_compacts_positions() {
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path().join("app")).unwrap();
    let source = root.path().join("original.wav");
    wav(&source);
    let tracks = TrackService::new(db.clone());
    let entries: Vec<_> = (0..4)
        .map(|_| tracks.import_local(&source).unwrap())
        .collect();
    let lists = PlaylistService::new(db.clone());
    let first = lists.create_playlist("First").unwrap();
    let second = lists.create_playlist("Second").unwrap();
    for track in &entries {
        lists.add_track(first, track.id).unwrap();
    }
    lists.add_track(second, entries[1].id).unwrap();
    assert!(lists.remove_track(first, entries[1].id).unwrap());
    assert!(!lists.remove_track(first, entries[1].id).unwrap());
    assert_eq!(
        lists
            .list_playlist_tracks(first)
            .unwrap()
            .iter()
            .map(|track| track.id)
            .collect::<Vec<_>>(),
        [entries[0].id, entries[2].id, entries[3].id]
    );
    assert_eq!(
        lists.list_playlist_tracks(second).unwrap()[0].id,
        entries[1].id
    );
    assert!(tracks.audio_path(&entries[1]).unwrap().is_file());
    let conn = db.connect().unwrap();
    let mut stmt = conn
        .prepare("SELECT position FROM playlist_tracks WHERE playlist_id=?1 ORDER BY position")
        .unwrap();
    assert_eq!(
        stmt.query_map([first], |row| row.get::<_, i64>(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap(),
        [0, 1, 2]
    );
    lists.add_track(first, entries[1].id).unwrap();
    assert_eq!(
        lists
            .list_playlist_tracks(first)
            .unwrap()
            .last()
            .unwrap()
            .id,
        entries[1].id
    );
}

#[test]
fn deleting_from_storage_removes_audio_and_all_memberships_but_preserves_original() {
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path().join("app")).unwrap();
    let source = root.path().join("original.wav");
    wav(&source);
    let tracks = TrackService::new(db.clone());
    let deleted = tracks.import_local(&source).unwrap();
    let keep = tracks.import_local(&source).unwrap();
    let lists = PlaylistService::new(db.clone());
    let first = lists.create_playlist("First").unwrap();
    let second = lists.create_playlist("Second").unwrap();
    for list in [first, second] {
        lists.add_track(list, deleted.id).unwrap();
        lists.add_track(list, keep.id).unwrap();
    }
    tracks.delete_track(deleted.id).unwrap();
    assert!(source.is_file());
    assert!(!tracks.audio_path(&deleted).unwrap().exists());
    assert_eq!(
        tracks.list_tracks().unwrap().as_slice(),
        std::slice::from_ref(&keep)
    );
    for list in [first, second] {
        assert_eq!(
            lists.list_playlist_tracks(list).unwrap().as_slice(),
            std::slice::from_ref(&keep)
        );
    }
    assert_eq!(fs::read_dir(db.root().join("staging")).unwrap().count(), 0);
    fs::remove_file(tracks.audio_path(&keep).unwrap()).unwrap();
    tracks.delete_track(keep.id).unwrap();
    assert!(tracks.list_tracks().unwrap().is_empty());
}

#[test]
fn deleting_rolls_back_file_move_when_sqlite_refuses_the_change() {
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path().join("app")).unwrap();
    let source = root.path().join("original.wav");
    wav(&source);
    let tracks = TrackService::new(db.clone());
    let track = tracks.import_local(&source).unwrap();
    db.connect().unwrap().execute_batch("CREATE TRIGGER reject_delete BEFORE DELETE ON tracks BEGIN SELECT RAISE(ABORT, 'simulated failure'); END;").unwrap();
    assert!(tracks.delete_track(track.id).is_err());
    assert!(tracks.audio_path(&track).unwrap().is_file());
    assert_eq!(tracks.list_tracks().unwrap(), [track]);
    assert_eq!(fs::read_dir(db.root().join("staging")).unwrap().count(), 0);
}

#[test]
fn deleting_playlist_preserves_music_and_other_playlists_after_restart() {
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path().join("app")).unwrap();
    let source = root.path().join("original.wav");
    wav(&source);
    let tracks = TrackService::new(db.clone());
    let track = tracks.import_local(&source).unwrap();
    let lists = PlaylistService::new(db.clone());
    let deleted = lists.create_playlist("Delete me").unwrap();
    let keep = lists.create_playlist("Keep me").unwrap();
    for id in [deleted, keep] {
        lists.add_track(id, track.id).unwrap();
    }
    let image = root.path().join("cover.png");
    image::RgbaImage::from_pixel(16, 16, image::Rgba([80, 40, 120, 255]))
        .save(&image)
        .unwrap();
    shard::appearance::AppearanceService::new(db.clone())
        .set_cover(deleted, &image)
        .unwrap();
    let backgrounds = shard::backgrounds::BackgroundService::new(db.clone());
    backgrounds.set_image(deleted, &image).unwrap();
    backgrounds.set_image(0, &image).unwrap();
    let cover = lists.list_playlists().unwrap()[0]
        .cover_path
        .clone()
        .unwrap();
    let old_background = backgrounds
        .list()
        .unwrap()
        .into_iter()
        .find(|b| b.scope == deleted)
        .unwrap();
    let global_background = backgrounds
        .list()
        .unwrap()
        .into_iter()
        .find(|b| b.scope == 0)
        .unwrap();

    lists.delete_playlist(deleted).unwrap();
    assert!(!db.root().join(cover).exists());
    assert!(!db.root().join(old_background.original_path).exists());
    assert!(!db.root().join(old_background.display_path).exists());
    assert!(db.root().join(global_background.original_path).is_file());
    assert!(db.root().join(global_background.display_path).is_file());
    assert!(tracks.audio_path(&track).unwrap().is_file());
    assert!(source.is_file());

    let reopened = Database::open(db.root()).unwrap();
    assert_eq!(
        TrackService::new(reopened.clone())
            .list_tracks()
            .unwrap()
            .as_slice(),
        std::slice::from_ref(&track)
    );
    let lists = PlaylistService::new(reopened);
    assert_eq!(
        lists
            .list_playlists()
            .unwrap()
            .iter()
            .map(|p| p.id)
            .collect::<Vec<_>>(),
        [keep]
    );
    assert_eq!(lists.list_playlist_tracks(keep).unwrap(), [track]);
    assert!(lists.list_playlist_tracks(deleted).unwrap().is_empty());
    assert!(lists.delete_playlist(deleted).is_err());
}

#[test]
fn failed_playlist_deletion_preserves_appearance_and_memberships() {
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path()).unwrap();
    let lists = PlaylistService::new(db.clone());
    let id = lists.create_playlist("Keep").unwrap();
    let conn = db.connect().unwrap();
    fs::create_dir_all(db.root().join("artwork")).unwrap();
    fs::write(db.root().join("artwork/cover.png"), b"cover").unwrap();
    conn.execute(
        "INSERT INTO playlist_appearance (playlist_id,cover_path) VALUES (?1,'artwork/cover.png')",
        [id],
    )
    .unwrap();
    conn.execute_batch("CREATE TRIGGER reject_playlist_delete BEFORE DELETE ON playlists BEGIN SELECT RAISE(ABORT,'simulated failure'); END;").unwrap();
    assert!(lists.delete_playlist(id).is_err());
    assert_eq!(
        lists.list_playlists().unwrap()[0].cover_path.as_deref(),
        Some("artwork/cover.png")
    );
    assert!(db.root().join("artwork/cover.png").is_file());
}

#[test]
fn merging_playlists_is_atomic_deduplicates_and_keeps_source_order_and_assets() {
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path()).unwrap();
    let tracks = TrackService::new(db.clone());
    let lists = PlaylistService::new(db.clone());
    let mut ids = Vec::new();
    for n in 0..3 {
        let source = root.path().join(format!("{n}.wav"));
        wav(&source);
        ids.push(tracks.import_local(&source).unwrap().id);
    }
    let a = lists.create_playlist("A").unwrap();
    let b = lists.create_playlist("B").unwrap();
    lists.add_track(a, ids[1]).unwrap();
    lists.add_track(a, ids[0]).unwrap();
    lists.add_track(b, ids[0]).unwrap();
    lists.add_track(b, ids[2]).unwrap();
    let image = root.path().join("cover.png");
    image::RgbImage::from_pixel(8, 8, image::Rgb([50, 100, 150]))
        .save(&image)
        .unwrap();
    shard::appearance::AppearanceService::new(db.clone())
        .set_cover(a, &image)
        .unwrap();
    assert!(lists.merge_playlists(a, 99999, "Failed").is_err());
    assert_eq!(lists.list_playlists().unwrap().len(), 2);
    let merged = lists.merge_playlists(a, b, "Merged").unwrap();
    assert_eq!(
        lists
            .list_playlist_tracks(merged)
            .unwrap()
            .iter()
            .map(|t| t.id)
            .collect::<Vec<_>>(),
        [ids[1], ids[0], ids[2]]
    );
    assert_eq!(lists.list_playlist_tracks(a).unwrap().len(), 2);
    assert_eq!(lists.list_playlist_tracks(b).unwrap().len(), 2);
    let cover = lists
        .list_playlists()
        .unwrap()
        .into_iter()
        .find(|p| p.id == merged)
        .unwrap()
        .cover_path
        .unwrap();
    lists.delete_playlist(a).unwrap();
    assert!(root.path().join(cover).is_file());
    assert_eq!(tracks.list_tracks().unwrap().len(), 3);
    assert!(lists.merge_playlists(b, b, "Same").is_err());
    lists
        .add_track(shard::favorites::FAVORITES_ID, ids[1])
        .unwrap();
    let merged = lists
        .merge_playlists(b, shard::favorites::FAVORITES_ID, "With favorites")
        .unwrap();
    assert_eq!(
        lists
            .list_playlist_tracks(merged)
            .unwrap()
            .iter()
            .map(|t| t.id)
            .collect::<Vec<_>>(),
        [ids[0], ids[2], ids[1]]
    );
}

#[test]
fn embedded_artwork_is_imported_backfilled_and_removed_with_the_track() {
    use lofty::tag::TagExt;
    use lofty::{
        config::WriteOptions,
        picture::{MimeType, Picture, PictureType},
        tag::{Tag, TagType},
    };
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path()).unwrap();
    let service = TrackService::new(db.clone());
    let path = root.path().join("with-cover.wav");
    wav(&path);
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(20, 10, image::Rgb([180, 90, 30]))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    let mut tag = Tag::new(TagType::Id3v2);
    tag.push_picture(Picture::new_unchecked(
        PictureType::CoverFront,
        Some(MimeType::Png),
        None,
        bytes.into_inner(),
    ));
    tag.save_to_path(&path, WriteOptions::default()).unwrap();
    let track = service.import_local(&path).unwrap();
    let cover = shard::artwork::track_path(root.path(), &track);
    assert_eq!(image::image_dimensions(&cover).unwrap(), (640, 640));
    std::fs::remove_file(&cover).unwrap();
    let list = PlaylistService::new(db.clone());
    let id = list.create_playlist("Album").unwrap();
    list.add_track(id, track.id).unwrap();
    assert_eq!(
        service
            .refresh_artwork(&std::sync::atomic::AtomicBool::new(false))
            .unwrap(),
        1
    );
    assert!(cover.is_file());
    assert!(list.list_playlists().unwrap()[0].cover_path.is_some());
    assert_eq!(
        service
            .refresh_artwork(&std::sync::atomic::AtomicBool::new(false))
            .unwrap(),
        0
    );
    service.delete_track(track.id).unwrap();
    assert!(!cover.exists());
    assert!(path.is_file());
}

#[test]
fn automatic_playlist_artwork_preserves_a_manual_cover() {
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path()).unwrap();
    let id = PlaylistService::new(db.clone())
        .create_playlist("Album")
        .unwrap();
    let service = shard::appearance::AppearanceService::new(db.clone());
    let a = root.path().join("a.png");
    let b = root.path().join("b.png");
    image::RgbImage::from_pixel(8, 8, image::Rgb([50, 100, 150]))
        .save(&a)
        .unwrap();
    image::RgbImage::from_pixel(8, 8, image::Rgb([200, 100, 50]))
        .save(&b)
        .unwrap();
    service.set_cover(id, &a).unwrap();
    let before = PlaylistService::new(db.clone()).list_playlists().unwrap()[0]
        .cover_path
        .clone();
    service.set_cover_if_missing(id, &b).unwrap();
    assert_eq!(
        before,
        PlaylistService::new(db).list_playlists().unwrap()[0].cover_path
    );
}
