use super::*;
use crate::track_exchange::{Document, PlaylistMetadata, RemoteTrackList, TrackMetadata};
use crate::youtube::{DownloadedAudio, YoutubeEntry};

impl TrackService {
    /// Export selected playlists in order, or the complete library, without duplicates.
    pub fn export_tracks_json(&self, selected: Option<&[i64]>, path: &Path) -> Result<usize> {
        let playlists = PlaylistService::new(self.db.clone());
        let mut available = playlists.list_playlists()?;
        available.push(crate::favorites::FavoritesService::new(self.db.clone()).playlist()?);
        let mut tracks = Vec::new();
        let mut memberships = Vec::new();
        if let Some(selected) = selected {
            ensure!(!selected.is_empty(), tr("Выберите хотя бы один плейлист"));
            let mut seen = std::collections::HashSet::new();
            for &id in selected.iter().filter(|&&id| seen.insert(id)) {
                let playlist = available
                    .iter()
                    .find(|p| p.id == id)
                    .context(tr("Плейлист не найден"))?;
                let start = tracks.len();
                tracks.extend(playlists.list_playlist_tracks(id)?);
                memberships.push(PlaylistMetadata {
                    name: playlist.name.clone(),
                    tracks: (start..tracks.len()).collect(),
                });
            }
        } else {
            tracks = self.list_tracks()?;
        }
        let entries = tracks
            .iter()
            .map(|t| crate::download_duplicates::Entry {
                url: t.source_url.clone().unwrap_or_default(),
                title: t.title.clone(),
                artist: t.artist.clone(),
                duration_ms: t.duration_ms,
            })
            .collect::<Vec<_>>();
        let duplicates = crate::download_duplicates::inspect(&[], &entries);
        let original_ids = tracks.iter().map(|t| t.id).collect::<Vec<_>>();
        let earlier = duplicates
            .iter()
            .filter_map(|d| d.earlier_index.map(|i| (d.index, i)))
            .collect::<std::collections::HashMap<_, _>>();
        let mut remap = Vec::with_capacity(tracks.len());
        let mut unique = Vec::new();
        let mut ids = std::collections::HashMap::new();
        for (index, track) in tracks.into_iter().enumerate() {
            if let Some(&existing) = ids.get(&track.id) {
                remap.push(existing);
            } else if let Some(&earlier) = earlier.get(&index) {
                remap.push(remap[earlier]);
                ids.insert(track.id, remap[earlier]);
            } else {
                ids.insert(track.id, unique.len());
                remap.push(unique.len());
                unique.push(track);
            }
        }
        for playlist in &mut memberships {
            let mut seen = std::collections::HashSet::new();
            playlist.tracks = playlist
                .tracks
                .iter()
                .map(|&i| remap[i])
                .filter(|&i| seen.insert(i))
                .collect();
        }
        let favorites = crate::favorites::FavoritesService::new(self.db.clone()).ids()?;
        let ignored = crate::ignored::IgnoredTracksService::new(self.db.clone()).ids()?;
        let mut tracks = unique.iter().map(TrackMetadata::from).collect::<Vec<_>>();
        for (index, id) in original_ids.iter().enumerate() {
            let track = &mut tracks[remap[index]];
            track.favorite |= favorites.contains(id);
            track.ignored |= ignored.contains(id);
        }
        for track in &mut tracks {
            track.favorite &= !track.ignored;
        }
        let mut document = Document::new(None, tracks);
        document.playlists = memberships;
        crate::track_exchange::write(&document, path)
    }

    /// Read public track metadata only; never import or download audio.
    pub fn tracks_json_from_url(
        &self,
        input: &str,
        cookies: Option<crate::download_tools::DownloadCookies>,
        cancel: &AtomicBool,
    ) -> Result<RemoteTrackList> {
        let url = validate_music_url(input)?;
        ensure!(
            !cancel.load(Ordering::Relaxed),
            tr("Получение списка отменено")
        );
        let document = if url.host_str() == Some("open.spotify.com") {
            document_from_collection(crate::spotify::fetch(&url, cancel)?)?
        } else if url.host_str().is_some_and(crate::yandex::is_host) {
            document_from_collection(crate::yandex::fetch(&url, cancel)?)?
        } else {
            return self.tracks_json_youtube_with_source(
                &url,
                &YoutubeClient::with_cookies(self.db.root(), cookies)?,
                cancel,
            );
        };
        ensure!(
            !cancel.load(Ordering::Relaxed),
            tr("Получение списка отменено")
        );
        remote_list(document)
    }

    pub(super) fn tracks_json_youtube_with_source(
        &self,
        url: &url::Url,
        source: &impl YoutubeSource,
        cancel: &AtomicBool,
    ) -> Result<RemoteTrackList> {
        ensure!(
            !cancel.load(Ordering::Relaxed),
            tr("Получение списка отменено")
        );
        let (name, entries) = if let Some(playlist) = playlist_url(url) {
            let playlist = source.playlist(&playlist, cancel)?;
            (Some(playlist.title), playlist.entries)
        } else {
            (None, vec![source.entry(url, cancel)?])
        };
        ensure!(
            !cancel.load(Ordering::Relaxed),
            tr("Получение списка отменено")
        );
        let tracks = entries
            .into_iter()
            .map(|track| TrackMetadata {
                title: track.title,
                artist: track.artist,
                source_url: track.url.map(|u| u.to_string()),
                duration_ms: track.duration_ms,
                created_at: None,
                favorite: false,
                ignored: false,
            })
            .collect();
        remote_list(Document::new(
            name.map(|s| export_playlist_name(&s)),
            tracks,
        ))
    }

    pub fn download_tracks_json_with_options(
        &self,
        document: &Document,
        cancel: &AtomicBool,
        progress: impl FnMut(YoutubeProgress),
        options: DownloadOptions,
        mut decide: impl FnMut(&[DuplicateTrack]) -> Result<Vec<DuplicateDecision>>,
    ) -> Result<YoutubeDownloadReport> {
        document.validate()?;
        ensure!(
            document.downloadable_count() > 0,
            tr("В JSON нет треков с доступными ссылками для загрузки")
        );
        let source = JsonSource::new(self.db.root(), document, options.cookies.clone())?;
        self.download_tracks_json_with_source(
            document,
            &source,
            cancel,
            progress,
            options,
            &mut decide,
        )
    }

    pub(super) fn download_tracks_json_with_source(
        &self,
        document: &Document,
        source: &impl YoutubeSource,
        cancel: &AtomicBool,
        progress: impl FnMut(YoutubeProgress),
        options: DownloadOptions,
        decide: &mut impl FnMut(&[DuplicateTrack]) -> Result<Vec<DuplicateDecision>>,
    ) -> Result<YoutubeDownloadReport> {
        let downloadable = document
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.source_url.is_some())
            .collect::<Vec<_>>();
        let entries = downloadable
            .iter()
            .filter_map(|(_, track)| {
                track
                    .source_url
                    .as_ref()
                    .map(|link| -> Result<YoutubeEntry> {
                        Ok(YoutubeEntry {
                            title: track.title.clone(),
                            artist: track.artist.clone(),
                            duration_ms: track.duration_ms,
                            url: Some(crate::track_exchange::track_url(link)?),
                        })
                    })
            })
            .collect::<Result<Vec<_>>>()?;
        let mut report = self.download_entries(
            DownloadBatch {
                playlist: YoutubePlaylist {
                    title: String::new(),
                    entries,
                },
                is_playlist: false,
            },
            source,
            cancel,
            progress,
            DownloadOptions {
                warn_duplicates: false,
                ignore_duplicates: true,
                ..options
            },
            decide,
        )?;
        // Restore portable Shard attributes only on newly downloaded tracks. Reusing
        // a duplicate must not change the user's existing title or playback choices.
        let mut metadata_by_id = std::collections::HashMap::new();
        for (index, track) in &report.resolved_tracks {
            metadata_by_id
                .entry(track.id)
                .or_insert(downloadable[*index].1);
        }
        for track in &mut report.tracks {
            if let Some(metadata) = metadata_by_id.get(&track.id)
                && let Err(error) = self.restore_json_metadata(track, metadata)
            {
                report.failures.push(YoutubeFailure {
                    title: track.title.clone(),
                    message: format!(
                        "{}: {error:#}",
                        tr("Не удалось восстановить метаданные трека")
                    ),
                });
            }
        }
        let resolved = report
            .resolved_tracks
            .iter()
            .map(|(index, track)| (downloadable[*index].0, track.id))
            .collect::<std::collections::HashMap<_, _>>();
        let playlists = PlaylistService::new(self.db.clone());
        for playlist in &document.playlists {
            // Keep the successfully downloaded prefix after cancellation, as with normal downloads.
            if report.cancelled && !playlist.tracks.iter().any(|i| resolved.contains_key(i)) {
                continue;
            }
            let result = (|| -> Result<i64> {
                let id = playlists.create_playlist(&playlist.name)?;
                if report.playlist_id.is_none() {
                    report.playlist_id = Some(id);
                }
                for track in playlist.tracks.iter().filter_map(|i| resolved.get(i)) {
                    playlists.add_track(id, *track)?;
                }
                Ok(id)
            })();
            if let Err(error) = result {
                report.failures.push(YoutubeFailure {
                    title: playlist.name.clone(),
                    message: format!("{error:#}"),
                });
            }
        }
        Ok(report)
    }

    fn restore_json_metadata(&self, track: &mut Track, metadata: &TrackMetadata) -> Result<()> {
        let mut conn = self.db.connect()?;
        let tx = conn.transaction()?;
        tx.execute("UPDATE tracks SET title=?2, artist=?3, created_at=COALESCE(?4, created_at) WHERE id=?1",
            rusqlite::params![track.id, metadata.title, metadata.artist, metadata.created_at])?;
        if metadata.ignored {
            tx.execute(
                "INSERT OR IGNORE INTO ignored_tracks(track_id) VALUES (?1)",
                [track.id],
            )?;
        } else if metadata.favorite {
            tx.execute(
                "INSERT OR IGNORE INTO favorites(track_id) VALUES (?1)",
                [track.id],
            )?;
        }
        tx.commit()?;
        *track = self.repository.get(track.id)?;
        Ok(())
    }
}

fn export_playlist_name(name: &str) -> String {
    let name: String = name.trim().chars().take(100).collect();
    if name.is_empty() {
        tr("Плейлист").to_owned()
    } else {
        name
    }
}

fn document_from_collection(collection: crate::music_metadata::Collection) -> Result<Document> {
    let name = collection
        .is_collection
        .then(|| export_playlist_name(&collection.title));
    let tracks = collection
        .tracks
        .into_iter()
        .map(|track| -> Result<TrackMetadata> {
            Ok(TrackMetadata {
                title: track.title,
                artist: track.artist,
                source_url: Some(track.url.to_string()),
                duration_ms: track.duration_ms.map(i64::try_from).transpose()?,
                created_at: None,
                favorite: false,
                ignored: false,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Document::new(name, tracks))
}

fn remote_list(mut document: Document) -> Result<RemoteTrackList> {
    document.validate()?;
    let entries = document
        .tracks
        .iter()
        .map(|t| crate::download_duplicates::Entry {
            title: t.title.clone(),
            artist: t.artist.clone(),
            url: t.source_url.clone().unwrap_or_default(),
            duration_ms: t.duration_ms,
        })
        .collect::<Vec<_>>();
    let duplicates = crate::download_duplicates::inspect(&[], &entries)
        .into_iter()
        .filter_map(|d| d.earlier_index.map(|i| (d.index, i)))
        .collect::<std::collections::HashMap<_, _>>();
    let mut remap = Vec::with_capacity(document.tracks.len());
    let mut unique = Vec::new();
    for (index, track) in document.tracks.into_iter().enumerate() {
        if let Some(&earlier) = duplicates.get(&index) {
            remap.push(remap[earlier]);
        } else {
            remap.push(unique.len());
            unique.push(track);
        }
    }
    document.tracks = unique;
    for playlist in &mut document.playlists {
        let mut seen = std::collections::HashSet::new();
        playlist.tracks = playlist
            .tracks
            .iter()
            .map(|&i| remap[i])
            .filter(|i| seen.insert(*i))
            .collect();
    }
    let unavailable = document
        .tracks
        .iter()
        .filter(|t| t.source_url.is_none())
        .count();
    Ok(RemoteTrackList {
        document,
        unavailable,
    })
}

/// YouTube URLs download directly; Spotify/Yandex tracks use the existing
/// metadata matcher without fetching the playlist again.
struct JsonSource {
    metadata: crate::music_metadata::MetadataSource,
}
impl JsonSource {
    fn new(
        root: &Path,
        document: &Document,
        cookies: Option<crate::download_tools::DownloadCookies>,
    ) -> Result<Self> {
        let tracks = document
            .tracks
            .iter()
            .filter_map(|track| {
                track.source_url.as_ref().map(|link| {
                    Ok(crate::music_metadata::CollectionTrack {
                        artwork_url: None,
                        title: track.title.clone(),
                        artist: track.artist.clone(),
                        url: crate::track_exchange::track_url(link)?,
                        duration_ms: track.duration_ms.map(|v| v as u64),
                    })
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            metadata: crate::music_metadata::MetadataSource {
                youtube: YoutubeClient::with_cookies(root, cookies)?,
                collection: crate::music_metadata::Collection {
                    artwork_url: None,
                    title: String::new(),
                    tracks,
                    is_collection: !document.playlists.is_empty(),
                    use_collection_artwork: false,
                },
            },
        })
    }
}
impl YoutubeSource for JsonSource {
    fn playlist(&self, _: &url::Url, _: &AtomicBool) -> Result<YoutubePlaylist> {
        Ok(self.metadata.entries())
    }

    fn track(
        &self,
        url: &url::Url,
        staging: &Path,
        cancel: &AtomicBool,
    ) -> Result<DownloadedAudio> {
        let mut audio = if url.host_str() == Some("open.spotify.com")
            || url.host_str().is_some_and(crate::yandex::is_host)
        {
            self.metadata.track(url, staging, cancel)?
        } else {
            self.metadata.youtube.track(url, staging, cancel)?
        };
        if let Some(track) = self
            .metadata
            .collection
            .tracks
            .iter()
            .find(|t| &t.url == url)
        {
            audio.info.track = Some(track.title.clone());
            audio.info.artist = Some(track.artist.clone());
        }
        Ok(audio)
    }
}

#[cfg(test)]
mod export_tests {
    use super::*;

    #[test]
    fn spotify_and_yandex_metadata_exports_preserve_order_and_deduplicate_sources() {
        for link in [
            "https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC",
            "https://music.yandex.ru/track/123",
        ] {
            let track = crate::music_metadata::CollectionTrack {
                title: "Song".into(),
                artist: "Artist, Guest".into(),
                url: url::Url::parse(link).unwrap(),
                duration_ms: Some(123456),
                artwork_url: None,
            };
            let document = document_from_collection(crate::music_metadata::Collection {
                title: " Mix ".into(),
                tracks: vec![track.clone(), track],
                is_collection: true,
                artwork_url: None,
                use_collection_artwork: false,
            })
            .unwrap();
            let list = remote_list(document).unwrap();
            assert_eq!(list.document.tracks.len(), 1);
            assert_eq!(list.document.tracks[0].source_url.as_deref(), Some(link));
            assert_eq!(list.document.tracks[0].duration_ms, Some(123456));
            assert_eq!(list.document.tracks[0].artist, "Artist, Guest");
            assert_eq!(list.document.playlists[0].name, "Mix");
            assert_eq!(list.document.playlists[0].tracks, [0]);
            assert_eq!(list.unavailable, 0);
        }
    }
}
