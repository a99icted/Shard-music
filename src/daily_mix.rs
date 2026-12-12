//! Metadata-only daily recommendations. Reading history never changes statistics.
use crate::{
    db::Database, i18n::tr, models::Playlist, repositories::PlaylistRepository,
    services::TrackService,
};
use anyhow::Result;
use rand::{Rng, SeedableRng, rngs::StdRng};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::collections::{HashMap, HashSet};

const MIN_TRACKS: usize = 5;
const TARGET_TRACKS: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MixType {
    Recent,
    Classic,
    Rediscover,
    Fresh,
}

impl MixType {
    pub fn key(self) -> &'static str {
        match self {
            Self::Recent => "daily_recent",
            Self::Classic => "daily_classic",
            Self::Rediscover => "daily_rediscover",
            Self::Fresh => "daily_fresh",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "daily_recent" => Some(Self::Recent),
            "daily_classic" => Some(Self::Classic),
            "daily_rediscover" => Some(Self::Rediscover),
            "daily_fresh" => Some(Self::Fresh),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Recent => tr("Микс #1"),
            Self::Classic => tr("Микс #2"),
            Self::Rediscover => tr("Микс #3"),
            Self::Fresh => tr("Микс #4"),
        }
    }
}

#[derive(Clone)]
pub struct DailyMixService {
    db: Database,
}

impl DailyMixService {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn ensure_daily_mixes(&self) -> Result<Vec<Playlist>> {
        self.generate(false)
    }

    pub fn regenerate_daily_mixes(&self) -> Result<Vec<Playlist>> {
        self.generate(true)
    }

    pub fn list_daily_mixes(&self) -> Result<Vec<Playlist>> {
        Ok(PlaylistRepository::new(self.db.clone())
            .list_playlists()?
            .into_iter()
            .filter(|p| p.mix_type.is_some() && p.track_count >= MIN_TRACKS as i64)
            .collect())
    }

    fn generate(&self, force: bool) -> Result<Vec<Playlist>> {
        let mut conn = self.db.connect()?;
        // Navigation normally only reads today's mixes. Avoid competing with
        // downloads/playback for the writer when there is nothing to generate.
        if !force {
            let current: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM daily_mix_state WHERE id=1 AND generated_day=date('now','localtime'))",
                [],
                |r| r.get(0),
            )?;
            if current {
                return self.list_daily_mixes();
            }
        }
        // Serializes startup, explicit refreshes and library writers across connections.
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let today: String = tx.query_row("SELECT date('now','localtime')", [], |r| r.get(0))?;
        self.generate_on(&tx, force, &today)?;
        tx.commit()?;
        self.list_daily_mixes()
    }

    fn generate_on(&self, conn: &Connection, force: bool, today: &str) -> Result<()> {
        let previous: Option<String> = conn
            .query_row(
                "SELECT generated_day FROM daily_mix_state WHERE id=1",
                [],
                |r| r.get(0),
            )
            .optional()?;
        if !force && previous.as_deref() == Some(today) {
            return Ok(());
        }

        let candidates = self.candidates(conn, today)?;
        let mut kinds = vec![MixType::Recent, MixType::Classic];
        if candidates.len() >= 30 {
            kinds.push(MixType::Rediscover);
            if candidates.iter().filter(|c| c.added_days <= 30.).count() >= MIN_TRACKS {
                kinds.push(MixType::Fresh);
            }
        }
        let mut used = HashMap::new();
        let mut keep = HashSet::new();
        // Stable daily variation, including after restart; scores remain the main signal.
        let seed = today
            .bytes()
            .fold(0u64, |seed, b| seed.wrapping_mul(31).wrapping_add(b as u64));
        for (index, kind) in kinds.into_iter().enumerate() {
            let ids = select(&candidates, kind, &used, seed.wrapping_add(index as u64));
            if ids.len() < MIN_TRACKS {
                continue;
            }
            let existing = conn
                .query_row(
                    "SELECT playlist_id FROM daily_mixes WHERE mix_type=?1",
                    [kind.key()],
                    |r| r.get::<_, i64>(0),
                )
                .optional()?;
            let id = if let Some(id) = existing {
                id
            } else {
                conn.execute("INSERT INTO playlists(name) VALUES (?1)", [kind.name()])?;
                let id = conn.last_insert_rowid();
                conn.execute(
                    "INSERT INTO daily_mixes(playlist_id,mix_type,generated_day) VALUES (?1,?2,?3)",
                    params![id, kind.key(), today],
                )?;
                id
            };
            conn.execute("UPDATE daily_mixes SET generated_day=?2,generated_at=CURRENT_TIMESTAMP WHERE playlist_id=?1", params![id,today])?;
            conn.execute("DELETE FROM playlist_tracks WHERE playlist_id=?1", [id])?;
            for (position, track) in ids.iter().enumerate() {
                conn.execute(
                    "INSERT INTO playlist_tracks(playlist_id,track_id,position) VALUES (?1,?2,?3)",
                    params![id, track, position as i64],
                )?;
                *used.entry(*track).or_insert(0usize) += 1;
            }
            keep.insert(id);
        }
        let existing: Vec<i64> = conn
            .prepare("SELECT playlist_id FROM daily_mixes")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for id in existing {
            if !keep.contains(&id) {
                conn.execute("DELETE FROM playlists WHERE id=?1", [id])?;
            }
        }
        conn.execute("INSERT INTO daily_mix_state(id,generated_day) VALUES (1,?1) ON CONFLICT(id) DO UPDATE SET generated_day=excluded.generated_day", [today])?;
        Ok(())
    }

    fn candidates(&self, conn: &Connection, today: &str) -> Result<Vec<Candidate>> {
        // Like StatisticsService::rankings, sum midnight fragments BEFORE qualifying a play.
        // Legacy data has no dates and contributes only to lifetime totals.
        let mut query = conn.prepare(
            "WITH sessions AS (
            SELECT track_key,session,MAX(threshold_ms) threshold,SUM(listened_ms) ms,
                SUM(CASE WHEN day>=date(?1,'-29 days') THEN listened_ms ELSE 0 END) recent_ms,
                SUM(CASE WHEN day>=date(?1,'-6 days') THEN listened_ms ELSE 0 END) week_ms,
                MAX(day) last_day
            FROM listening_entries WHERE day<=?1 GROUP BY track_key,session
        ), combined AS (
            SELECT track_key,ms>=threshold plays,ms,recent_ms>=threshold recent_plays,
                recent_ms,week_ms>=threshold week_plays,last_day FROM sessions
            UNION ALL SELECT track_key,plays,listened_ms,0,0,0,NULL FROM listening_legacy
        ), history AS (
            SELECT track_key,SUM(plays) plays,SUM(ms) ms,SUM(recent_plays) recent_plays,
                SUM(recent_ms) recent_ms,SUM(week_plays) week_plays,MAX(last_day) last_day
            FROM combined GROUP BY track_key
        ) SELECT t.id,COALESCE(h.plays,0),COALESCE(h.ms,0),COALESCE(h.recent_plays,0),
            COALESCE(h.recent_ms,0),COALESCE(h.week_plays,0),
            COALESCE(julianday(?1)-julianday(h.last_day),3650),
            MAX(0,COALESCE(julianday(?1)-julianday(date(t.created_at,'localtime')),3650)),
            EXISTS(SELECT 1 FROM favorites f WHERE f.track_id=t.id)
        FROM tracks t LEFT JOIN listening_track_keys k ON k.track_id=t.id
        LEFT JOIN history h ON h.track_key=k.track_key
        WHERE NOT EXISTS(SELECT 1 FROM ignored_tracks i WHERE i.track_id=t.id)",
        )?;
        let metrics: HashMap<i64, Candidate> = query
            .query_map([today], |r| {
                let id = r.get(0)?;
                Ok((
                    id,
                    Candidate {
                        id,
                        artist: String::new(),
                        plays: r.get::<_, f64>(1)?,
                        ms: r.get(2)?,
                        recent_plays: r.get(3)?,
                        recent_ms: r.get(4)?,
                        week_plays: r.get(5)?,
                        last_days: r.get(6)?,
                        added_days: r.get(7)?,
                        favorite: r.get(8)?,
                        affinity: 0.,
                        recent_affinity: 0.,
                    },
                ))
            })?
            .collect::<rusqlite::Result<_>>()?;
        let service = TrackService::new(self.db.clone());
        let mut candidates = Vec::new();
        for track in service.list_tracks()? {
            let Some(candidate) = metrics.get(&track.id) else {
                continue;
            };
            // Reuse the managed-path validation and filesystem check from TrackService.
            let valid = service
                .audio_path(&track)
                .ok()
                .and_then(|p| std::fs::metadata(p).ok())
                .is_some_and(|m| m.is_file() && m.len() > 0);
            if !valid {
                continue;
            }
            let mut candidate = candidate.clone();
            candidate.artist = track
                .artist
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase();
            candidates.push(candidate);
        }
        let mut artists = HashMap::<String, (f64, f64)>::new();
        for c in &candidates {
            if c.artist.is_empty() {
                continue;
            }
            let a = artists.entry(c.artist.clone()).or_default();
            a.0 += c.plays + c.ms / 180_000. + if c.favorite { 3. } else { 0. };
            a.1 += c.recent_plays + c.recent_ms / 180_000. + if c.favorite { 2. } else { 0. };
        }
        for c in &mut candidates {
            if let Some(&(all, recent)) = artists.get(&c.artist) {
                c.affinity = all.ln_1p();
                c.recent_affinity = recent.ln_1p();
            }
        }
        Ok(candidates)
    }
}

#[derive(Clone, Default)]
struct Candidate {
    id: i64,
    artist: String,
    plays: f64,
    ms: f64,
    recent_plays: f64,
    recent_ms: f64,
    week_plays: f64,
    last_days: f64,
    added_days: f64,
    favorite: bool,
    affinity: f64,
    recent_affinity: f64,
}

fn score(c: &Candidate, kind: MixType) -> f64 {
    let favorite = if c.favorite { 1. } else { 0. };
    let recent = c.recent_plays.ln_1p() + 0.4 * (c.recent_ms / 60_000.).ln_1p();
    let lifetime = c.plays.ln_1p() + 0.4 * (c.ms / 60_000.).ln_1p();
    let recency = 1. / (1. + c.last_days.max(0.) / 7.);
    let novelty = 1. / (1. + c.plays) + (c.last_days.max(0.) / 90.).min(1.);
    let fatigue = c.week_plays.ln_1p();
    match kind {
        MixType::Recent => 4. * recent + c.recent_affinity + 2. * recency + 3. * favorite,
        MixType::Classic => 4. * lifetime + c.affinity + 3. * favorite - 4. * fatigue,
        MixType::Rediscover => {
            3. * c.affinity + 4. * novelty + favorite - 3. * fatigue - 2. * recency
        }
        MixType::Fresh => {
            10. / (1. + c.added_days / 7.) + 0.5 * lifetime + 0.5 * c.affinity + favorite
        }
    }
}

fn select(
    candidates: &[Candidate],
    kind: MixType,
    used: &HashMap<i64, usize>,
    seed: u64,
) -> Vec<i64> {
    let mut counts = HashMap::<&str, usize>::new();
    for c in candidates {
        *counts.entry(&c.artist).or_default() += 1;
    }
    // Find the largest feasible size first: the 25% cap applies to FINAL size.
    // Unknown artists share a bucket, so missing metadata cannot bypass diversity.
    let target = (MIN_TRACKS..=TARGET_TRACKS.min(candidates.len()))
        .rev()
        .find(|size| {
            counts
                .values()
                .map(|count| (*count).min(size / 4))
                .sum::<usize>()
                >= *size
        });
    let Some(target) = target else {
        return Vec::new();
    };
    let mut rng = StdRng::seed_from_u64(seed);
    let mut ranked: Vec<_> = candidates
        .iter()
        .map(|c| {
            let value = score(c, kind) - 2.5 * used.get(&c.id).copied().unwrap_or(0) as f64
                + rng.random_range(0.0..0.15);
            (c, value)
        })
        .collect();
    ranked.sort_by(|(a, sa), (b, sb)| sb.total_cmp(sa).then(a.id.cmp(&b.id)));
    let mut selected = Vec::new();
    counts.clear();
    let mut last = "";
    let mut run = 0;
    while selected.len() < target {
        let choices: Vec<_> = ranked
            .iter()
            .enumerate()
            .filter(|(_, (c, _))| {
                counts.get(c.artist.as_str()).copied().unwrap_or(0) < target / 4
                    && (last != c.artist || run < 2)
            })
            .take(3)
            .map(|(i, _)| i)
            .collect();
        if choices.is_empty() {
            break;
        }
        // Light local shuffle among the best three eligible tracks.
        let index = choices[if rng.random_bool(0.25) {
            rng.random_range(0..choices.len())
        } else {
            0
        }];
        let (c, _) = ranked.remove(index);
        if last == c.artist {
            run += 1;
        } else {
            last = &c.artist;
            run = 1;
        }
        *counts.entry(&c.artist).or_default() += 1;
        selected.push(c.id);
    }
    selected
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ignored::IgnoredTracksService, models::NewTrack, repositories::TrackRepository};

    fn candidate(id: i64, artist: &str) -> Candidate {
        Candidate {
            id,
            artist: artist.into(),
            last_days: 3650.,
            added_days: 3650.,
            ..Default::default()
        }
    }

    fn fixture(count: usize) -> (tempfile::TempDir, Database, DailyMixService) {
        let root = tempfile::tempdir().unwrap();
        let db = Database::open(root.path()).unwrap();
        for i in 0..count {
            add_track(&db, i, &format!("Artist {}", i % 10));
        }
        let service = DailyMixService::new(db.clone());
        (root, db, service)
    }

    fn add_track(db: &Database, index: usize, artist: &str) -> i64 {
        let path = format!("audio/{index}.wav");
        std::fs::write(db.root().join(&path), b"audio fixture").unwrap();
        TrackRepository::new(db.clone())
            .insert(&NewTrack {
                title: format!("Track {index}"),
                artist: artist.into(),
                file_path: path,
                duration_ms: Some(20000),
                source_url: None,
            })
            .unwrap()
            .id
    }

    #[test]
    fn scoring_reflects_each_mix_and_penalizes_recent_repetition() {
        let plain = candidate(1, "Artist");
        let recent = Candidate {
            recent_plays: 10.,
            recent_ms: 1000000.,
            last_days: 0.,
            ..plain.clone()
        };
        assert!(score(&recent, MixType::Recent) > score(&plain, MixType::Recent));
        let favorite = Candidate {
            favorite: true,
            ..plain.clone()
        };
        assert!(score(&favorite, MixType::Recent) > score(&plain, MixType::Recent));
        let classic = Candidate {
            plays: 30.,
            ms: 3000000.,
            ..plain.clone()
        };
        let overplayed = Candidate {
            week_plays: 15.,
            last_days: 0.,
            ..classic.clone()
        };
        assert!(score(&classic, MixType::Classic) > score(&plain, MixType::Classic));
        assert!(score(&classic, MixType::Classic) > score(&overplayed, MixType::Classic));
        let known = Candidate {
            affinity: 5.,
            ..plain.clone()
        };
        assert!(score(&known, MixType::Rediscover) > score(&plain, MixType::Rediscover));
        let known_heard = Candidate {
            plays: 30.,
            last_days: 0.,
            week_plays: 5.,
            ..known.clone()
        };
        assert!(score(&known, MixType::Rediscover) > score(&known_heard, MixType::Rediscover));
        let fresh = Candidate {
            added_days: 0.,
            ..plain.clone()
        };
        assert!(score(&fresh, MixType::Fresh) > score(&plain, MixType::Fresh));
    }

    #[test]
    fn selection_caps_final_artist_share_and_consecutive_tracks() {
        let candidates: Vec<_> = (0..120)
            .map(|id| {
                let artist = if id < 80 {
                    "Dominant".to_owned()
                } else {
                    format!("Artist {}", id % 7)
                };
                Candidate {
                    plays: if id < 80 { 100. } else { 0. },
                    ..candidate(id, &artist)
                }
            })
            .collect();
        for seed in 0..50 {
            let selected = select(&candidates, MixType::Classic, &HashMap::new(), seed);
            assert_eq!(selected.len(), 40);
            assert_eq!(
                selected.iter().collect::<HashSet<_>>().len(),
                selected.len()
            );
            let artists: Vec<_> = selected
                .iter()
                .map(|id| {
                    candidates
                        .iter()
                        .find(|c| c.id == *id)
                        .unwrap()
                        .artist
                        .as_str()
                })
                .collect();
            let mut counts = HashMap::new();
            for artist in &artists {
                *counts.entry(*artist).or_insert(0) += 1;
            }
            assert!(counts.values().all(|count| *count * 4 <= selected.len()));
            assert!(artists.windows(3).all(|w| w[0] != w[1] || w[1] != w[2]));
        }
    }

    #[test]
    fn tiny_and_artist_poor_libraries_have_no_invalid_mixes() {
        for count in 0..5 {
            let candidates: Vec<_> = (0..count)
                .map(|id| candidate(id, &id.to_string()))
                .collect();
            assert!(select(&candidates, MixType::Recent, &HashMap::new(), 0).is_empty());
        }
        let five: Vec<_> = (0..5).map(|id| candidate(id, &id.to_string())).collect();
        assert_eq!(select(&five, MixType::Recent, &HashMap::new(), 0).len(), 5);
        let one_artist: Vec<_> = (0..100).map(|id| candidate(id, "Only artist")).collect();
        assert!(select(&one_artist, MixType::Recent, &HashMap::new(), 0).is_empty());
        let unknown: Vec<_> = (0..40).map(|id| candidate(id, "")).collect();
        assert!(select(&unknown, MixType::Recent, &HashMap::new(), 0).is_empty());
    }

    #[test]
    fn sqlite_excludes_ignored_missing_empty_and_invalid_paths_without_deleting_tracks() {
        let (_root, db, service) = fixture(45);
        IgnoredTracksService::new(db.clone()).set(1, true).unwrap();
        std::fs::remove_file(db.root().join("audio/1.wav")).unwrap(); // id 2
        std::fs::write(db.root().join("audio/2.wav"), []).unwrap(); // id 3
        db.connect()
            .unwrap()
            .execute(
                "UPDATE tracks SET file_path='../outside.wav' WHERE id=4",
                [],
            )
            .unwrap();
        let mixes = service.regenerate_daily_mixes().unwrap();
        assert_eq!(mixes.len(), 4);
        for mix in &mixes {
            assert!(
                !PlaylistRepository::new(db.clone())
                    .add_track(mix.id, 1)
                    .unwrap()
            );
            let tracks = PlaylistRepository::new(db.clone())
                .list_playlist_tracks(mix.id)
                .unwrap();
            assert!((30..=40).contains(&tracks.len()));
            assert!(tracks.iter().all(|t| t.id > 4));
        }
        assert_eq!(
            TrackRepository::new(db.clone())
                .list_tracks()
                .unwrap()
                .len(),
            45
        );
        IgnoredTracksService::new(db.clone()).set(5, true).unwrap();
        let count: i64 = db
            .connect()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM playlist_tracks WHERE track_id=5",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn cached_mixes_can_be_read_while_another_connection_is_writing() {
        let (_root, db, service) = fixture(5);
        let expected = service.ensure_daily_mixes().unwrap();
        assert!(!expected.is_empty());
        let mut conn = db.connect().unwrap();
        let writer = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .unwrap();
        writer
            .execute("UPDATE tracks SET title='Pending metadata' WHERE id=1", [])
            .unwrap();
        assert_eq!(service.ensure_daily_mixes().unwrap(), expected);
        writer.rollback().unwrap();
    }

    #[test]
    fn ensure_is_idempotent_and_refresh_and_next_day_keep_ids_and_user_data() {
        let (_root, db, service) = fixture(45);
        let repo = PlaylistRepository::new(db.clone());
        let user = repo.create("My playlist").unwrap();
        repo.add_track(user, 1).unwrap();
        db.connect()
            .unwrap()
            .execute("INSERT INTO favorites(track_id) VALUES (1)", [])
            .unwrap();
        let first = service.ensure_daily_mixes().unwrap();
        let members: Vec<_> = first
            .iter()
            .map(|p| repo.list_playlist_tracks(p.id).unwrap())
            .collect();
        assert_eq!(first, service.ensure_daily_mixes().unwrap());
        assert_eq!(
            members,
            first
                .iter()
                .map(|p| repo.list_playlist_tracks(p.id).unwrap())
                .collect::<Vec<_>>()
        );
        assert_eq!(first, service.regenerate_daily_mixes().unwrap());
        let mut conn = db.connect().unwrap();
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .unwrap();
        let tomorrow: String = tx
            .query_row("SELECT date('now','localtime','+1 day')", [], |r| r.get(0))
            .unwrap();
        service.generate_on(&tx, false, &tomorrow).unwrap();
        tx.commit().unwrap();
        assert_eq!(
            first.iter().map(|p| p.id).collect::<Vec<_>>(),
            service
                .list_daily_mixes()
                .unwrap()
                .iter()
                .map(|p| p.id)
                .collect::<Vec<_>>()
        );
        assert_eq!(repo.list_playlists().unwrap().len(), 5);
        assert_eq!(repo.list_playlist_tracks(user).unwrap()[0].id, 1);
        assert_eq!(
            crate::favorites::FavoritesService::new(db.clone())
                .ids()
                .unwrap()
                .len(),
            1
        );
        assert!(
            conn.prepare("PRAGMA foreign_key_check")
                .unwrap()
                .query([])
                .unwrap()
                .next()
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn empty_generation_is_cached_and_small_library_creates_two_mixes() {
        let (_root, db, service) = fixture(0);
        assert!(service.ensure_daily_mixes().unwrap().is_empty());
        for i in 0..5 {
            add_track(&db, i, &format!("Artist {i}"));
        }
        assert!(service.ensure_daily_mixes().unwrap().is_empty());
        let small = service.regenerate_daily_mixes().unwrap();
        assert_eq!(small.len(), 2);
        assert!(small.iter().all(|p| p.track_count == 5));
        for id in 1..=5 {
            IgnoredTracksService::new(db.clone()).set(id, true).unwrap();
        }
        assert!(service.regenerate_daily_mixes().unwrap().is_empty());
        assert!(
            PlaylistRepository::new(db)
                .list_playlists()
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn failed_refresh_rolls_back_membership_and_generation_state() {
        let (_root, db, service) = fixture(5);
        let first = service.ensure_daily_mixes().unwrap();
        let repo = PlaylistRepository::new(db.clone());
        let members: Vec<_> = first
            .iter()
            .map(|p| repo.list_playlist_tracks(p.id).unwrap())
            .collect();
        db.connect()
            .unwrap()
            .execute_batch(
                "CREATE TRIGGER fail_daily_mix BEFORE INSERT ON playlist_tracks
            BEGIN SELECT RAISE(ABORT,'simulated failure'); END;",
            )
            .unwrap();
        assert!(service.regenerate_daily_mixes().is_err());
        assert_eq!(first, service.list_daily_mixes().unwrap());
        assert_eq!(
            members,
            first
                .iter()
                .map(|p| repo.list_playlist_tracks(p.id).unwrap())
                .collect::<Vec<_>>()
        );
        assert_eq!(first, service.ensure_daily_mixes().unwrap());
    }

    #[test]
    fn v7_migration_adds_mix_tables_without_changing_existing_playlists() {
        let (_root, db, _service) = fixture(5);
        let repo = PlaylistRepository::new(db.clone());
        let id = repo.create("Saved playlist").unwrap();
        repo.add_track(id, 1).unwrap();
        let before = repo.list_playlists().unwrap();
        db.connect()
            .unwrap()
            .execute_batch(
                "DROP TABLE daily_mixes; DROP TABLE daily_mix_state; PRAGMA user_version=7;",
            )
            .unwrap();
        let reopened = Database::open(db.root()).unwrap();
        let conn = reopened.connect().unwrap();
        assert_eq!(
            conn.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
                .unwrap(),
            8
        );
        assert_eq!(
            before,
            PlaylistRepository::new(reopened.clone())
                .list_playlists()
                .unwrap()
        );
        assert_eq!(
            PlaylistRepository::new(reopened.clone())
                .list_playlist_tracks(id)
                .unwrap()[0]
                .id,
            1
        );
        assert_eq!(
            DailyMixService::new(reopened)
                .ensure_daily_mixes()
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn history_counts_midnight_session_once_and_legacy_only_in_lifetime() {
        let (_root, db, service) = fixture(5);
        let conn = db.connect().unwrap();
        conn.execute_batch(
            "INSERT INTO listening_track_keys(track_id,track_key) VALUES (1,'one');
            INSERT INTO listening_entries VALUES
            ('midnight','2026-12-05','one','Track','Artist',10000,6000),
            ('midnight','2026-12-06','one','Track','Artist',10000,6000),
            ('skip','2026-12-06','one','Track','Artist',10000,2000);
            INSERT INTO listening_legacy VALUES ('one','Track','Artist',3,40000);
            INSERT INTO listening_sessions VALUES ('legacy-session',1,40000);",
        )
        .unwrap();
        let candidates = service.candidates(&conn, "2026-12-06").unwrap();
        let c = candidates.iter().find(|c| c.id == 1).unwrap();
        assert_eq!(c.plays, 4.);
        assert_eq!(c.ms, 54000.);
        assert_eq!(c.recent_plays, 1.);
        assert_eq!(c.recent_ms, 14000.);
        assert_eq!(c.week_plays, 1.);
        conn.execute("DELETE FROM tracks WHERE id=1", []).unwrap();
        conn.execute("INSERT INTO tracks(id,title,artist,file_path) VALUES (1,'Replacement','Artist','audio/0.wav')", []).unwrap();
        let candidates = service.candidates(&conn, "2026-12-06").unwrap();
        assert_eq!(candidates.iter().find(|c| c.id == 1).unwrap().plays, 0.);
    }
}
