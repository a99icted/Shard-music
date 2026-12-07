use super::*;
use std::collections::HashSet;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum TitleEdit {
    #[default]
    Keep,
    Set(String),
    Replace {
        find: String,
        replacement: String,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MetadataEdit {
    pub artist: Option<String>,
    pub title: TitleEdit,
}

#[derive(Debug, PartialEq, Eq)]
pub struct MetadataEditReport {
    pub updated: usize,
    pub unchanged: usize,
}

impl MetadataEdit {
    pub fn apply(&self, title: &str, artist: &str) -> Result<(String, String)> {
        let artist = match &self.artist {
            Some(artist) => {
                ensure!(!artist.trim().is_empty(), tr("Введите имя исполнителя"));
                artist.trim().to_owned()
            }
            None => artist.to_owned(),
        };
        let title = match &self.title {
            TitleEdit::Keep => title.to_owned(),
            TitleEdit::Set(value) => value.trim().to_owned(),
            TitleEdit::Replace { find, replacement } => {
                // Keep spaces and punctuation in the search literal, including
                // trailing spaces in artist prefixes such as "найтивыход - ".
                ensure!(!find.is_empty(), tr("Укажите фрагмент для замены"));
                if title.contains(find) {
                    title.replace(find, replacement).trim().to_owned()
                } else {
                    title.to_owned()
                }
            }
        };
        ensure!(
            !title.trim().is_empty(),
            tr("Название трека не может быть пустым")
        );
        ensure!(
            title.chars().count() <= 500 && artist.chars().count() <= 500,
            tr("Не больше 500 символов в каждом поле")
        );
        Ok((title, artist))
    }
}

impl TrackService {
    /// Read the latest values and commit the entire selection in one transaction.
    /// IDs, files, playlist positions, favorites and listening identities stay intact.
    pub fn edit_selected_metadata(
        &self,
        ids: &[i64],
        edit: &MetadataEdit,
    ) -> Result<MetadataEditReport> {
        let mut connection = self.db.connect()?;
        let tx = connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let mut seen = HashSet::new();
        let mut updates = Vec::new();
        let mut unchanged = 0;
        for &id in ids {
            if !seen.insert(id) {
                continue;
            }
            let (title, artist): (String, String) = tx
                .query_row("SELECT title,artist FROM tracks WHERE id=?1", [id], |row| {
                    Ok((row.get(0)?, row.get(1)?))
                })
                .with_context(|| {
                    localized_format!(
                        "Трек с ID {id} не найден",
                        "Track with ID {id} was not found"
                    )
                })?;
            let (next_title, next_artist) =
                edit.apply(&title, &artist).with_context(|| title.clone())?;
            if title == next_title && artist == next_artist {
                unchanged += 1;
            } else {
                updates.push((id, next_title, next_artist));
            }
        }
        for (id, title, artist) in &updates {
            tx.execute(
                "UPDATE tracks SET title=?2,artist=?3 WHERE id=?1",
                rusqlite::params![id, title, artist],
            )?;
        }
        tx.commit()?;
        Ok(MetadataEditReport {
            updated: updates.len(),
            unchanged,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_replacement_removes_artist_prefix_and_keeps_nonmatches() {
        let edit = MetadataEdit {
            artist: Some(" найтивыход ".into()),
            title: TitleEdit::Replace {
                find: "найтивыход - ".into(),
                replacement: String::new(),
            },
        };
        assert_eq!(
            edit.apply("найтивыход - 68 собак", "Farrys").unwrap(),
            ("68 собак".into(), "найтивыход".into())
        );
        assert_eq!(
            edit.apply("другой трек", "Farrys").unwrap().0,
            "другой трек"
        );
        assert_eq!(
            edit.apply("Найтивыход - 68 собак", "Farrys").unwrap().0,
            "Найтивыход - 68 собак"
        );
        let replace = MetadataEdit {
            title: TitleEdit::Replace {
                find: "[Live]".into(),
                replacement: "🎵".into(),
            },
            ..Default::default()
        };
        assert_eq!(
            replace.apply("[Live] Песня [Live]", "Автор").unwrap().0,
            "🎵 Песня 🎵"
        );
        let set = MetadataEdit {
            title: TitleEdit::Set(" Новое название ".into()),
            ..Default::default()
        };
        assert_eq!(
            set.apply("Старое", "Автор").unwrap(),
            ("Новое название".into(), "Автор".into())
        );
        assert!(
            MetadataEdit {
                title: TitleEdit::Replace {
                    find: String::new(),
                    replacement: "x".into()
                },
                ..Default::default()
            }
            .apply("Трек", "Автор")
            .is_err()
        );
        assert!(
            MetadataEdit {
                title: TitleEdit::Set(" ".into()),
                ..Default::default()
            }
            .apply("Трек", "Автор")
            .is_err()
        );
        assert!(
            MetadataEdit {
                artist: Some(" ".into()),
                ..Default::default()
            }
            .apply("Трек", "Автор")
            .is_err()
        );
        assert!(
            MetadataEdit {
                title: TitleEdit::Set("я".repeat(501)),
                ..Default::default()
            }
            .apply("Трек", "Автор")
            .is_err()
        );
    }

    fn fixture() -> (tempfile::TempDir, Database, Vec<Track>) {
        let root = tempfile::tempdir().unwrap();
        let db = Database::open(root.path()).unwrap();
        let repository = TrackRepository::new(db.clone());
        let tracks = [
            "найтивыход - 68 собак",
            "найтивыход - другой трек",
            "Без префикса",
        ]
        .into_iter()
        .enumerate()
        .map(|(index, title)| {
            repository
                .insert(&NewTrack {
                    title: title.into(),
                    artist: "Farrys".into(),
                    source_url: None,
                    file_path: format!("audio/{index}.wav"),
                    duration_ms: Some(60000),
                })
                .unwrap()
        })
        .collect();
        (root, db, tracks)
    }

    #[test]
    fn batch_edit_persists_and_preserves_membership_favorites_ignored_and_statistics() {
        let (root, db, tracks) = fixture();
        let playlist = PlaylistService::new(db.clone());
        let id = playlist.create_playlist("Test").unwrap();
        playlist.add_track(id, tracks[0].id).unwrap();
        crate::favorites::FavoritesService::new(db.clone())
            .set(tracks[0].id, true)
            .unwrap();
        crate::ignored::IgnoredTracksService::new(db.clone())
            .set(tracks[1].id, true)
            .unwrap();
        crate::statistics::StatisticsService::new(db.clone())
            .record("metadata-session", tracks[0].id, 20000, 1700000000)
            .unwrap();
        let edit = MetadataEdit {
            artist: Some("найтивыход".into()),
            title: TitleEdit::Replace {
                find: "найтивыход - ".into(),
                replacement: String::new(),
            },
        };
        let report = TrackService::new(db.clone())
            .edit_selected_metadata(&[tracks[0].id, tracks[1].id, tracks[0].id], &edit)
            .unwrap();
        assert_eq!(
            report,
            MetadataEditReport {
                updated: 2,
                unchanged: 0
            }
        );
        let repository = TrackRepository::new(Database::open(root.path()).unwrap());
        let updated = repository.get(tracks[0].id).unwrap();
        assert_eq!(updated.title, "68 собак");
        assert_eq!(updated.artist, "найтивыход");
        assert_eq!(updated.file_path, tracks[0].file_path);
        assert_eq!(updated.source_url, tracks[0].source_url);
        assert_eq!(repository.get(tracks[2].id).unwrap(), tracks[2]);
        assert_eq!(
            playlist.list_playlist_tracks(id).unwrap()[0].id,
            tracks[0].id
        );
        let connection = db.connect().unwrap();
        for (table, column, expected) in [
            ("favorites", "track_id", tracks[0].id),
            ("ignored_tracks", "track_id", tracks[1].id),
        ] {
            assert_eq!(
                connection
                    .query_row(&format!("SELECT {column} FROM {table}"), [], |r| r
                        .get::<_, i64>(0))
                    .unwrap(),
                expected
            );
        }
        assert_eq!(
            connection
                .query_row(
                    "SELECT listened_ms FROM listening_sessions WHERE id='metadata-session'",
                    [],
                    |r| r.get::<_, i64>(0)
                )
                .unwrap(),
            20000
        );
        assert_eq!(
            TrackService::new(db)
                .edit_selected_metadata(&[updated.id], &edit)
                .unwrap(),
            MetadataEditReport {
                updated: 0,
                unchanged: 1
            }
        );
    }

    #[test]
    fn invalid_empty_titles_missing_tracks_and_sql_failures_roll_back_the_whole_batch() {
        let (_root, db, tracks) = fixture();
        let service = TrackService::new(db.clone());
        let ids = tracks.iter().map(|track| track.id).collect::<Vec<_>>();
        let edit = MetadataEdit {
            title: TitleEdit::Replace {
                find: tracks[1].title.clone(),
                replacement: String::new(),
            },
            artist: Some("Новый автор".into()),
        };
        assert!(service.edit_selected_metadata(&ids, &edit).is_err());
        let edit = MetadataEdit {
            artist: Some("Новый автор".into()),
            ..Default::default()
        };
        assert!(
            service
                .edit_selected_metadata(&[ids[0], i64::MAX], &edit)
                .is_err()
        );
        db.connect().unwrap().execute_batch(&format!(
            "CREATE TRIGGER fail_metadata BEFORE UPDATE ON tracks WHEN OLD.id={} BEGIN SELECT RAISE(ABORT,'metadata failure'); END;", ids[1])).unwrap();
        assert!(service.edit_selected_metadata(&ids, &edit).is_err());
        for track in tracks {
            assert_eq!(service.repository.get(track.id).unwrap(), track);
        }
    }
}
