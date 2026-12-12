use crate::db::Database;
use anyhow::{Context, Result};
use rusqlite::params;

#[derive(Clone)]
pub struct StatisticsService {
    db: Database,
}

#[derive(Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct ListeningSummary {
    pub today_ms: i64,
    pub week: Vec<(String, i64)>,
    pub month_ms: i64,
    pub year_ms: i64,
    pub top: Vec<TopTrack>,
}

#[derive(Clone, PartialEq, Eq, serde::Serialize)]
pub struct TopTrack {
    pub id: i64,
    pub title: String,
    pub artist: String,
    pub plays: i64,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum StatisticsPeriod {
    Month,
    Year,
    #[default]
    AllTime,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct RankedTrack {
    pub title: String,
    pub artist: String,
    pub plays: i64,
    pub listened_ms: i64,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct RankedArtist {
    pub artist: String,
    pub plays: i64,
    pub listened_ms: i64,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct YearReview {
    pub year: i32,
    pub listened_ms: i64,
    pub unique_tracks: i64,
    pub unique_artists: i64,
    pub top_tracks: Vec<RankedTrack>,
    pub top_artists: Vec<RankedArtist>,
    pub busiest_day: Option<(String, i64)>,
    pub busiest_month: Option<(String, i64)>,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct StatisticsDashboard {
    pub holiday_review_viewed: bool,
    pub summary: ListeningSummary,
    pub enabled: bool,
    pub today: String,
    pub week_ms: i64,
    pub all_time_ms: i64,
    pub years: Vec<(i32, i64)>,
    pub months: Vec<(String, i64)>,
    pub top_tracks: Vec<RankedTrack>,
    pub top_artists: Vec<RankedArtist>,
    pub review: YearReview,
    pub detail_started_day: String,
    pub has_legacy_history: bool,
}

/// December shows the ending year; January 1–7 still celebrates the previous year.
pub fn holiday_review_year(date: &str) -> Option<i32> {
    let mut parts = date.split('-');
    let year: i32 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    match (month, day) {
        (12, 30..=31) => Some(year),
        (1, 1..=7) => Some(year - 1),
        _ => None,
    }
}

impl StatisticsService {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn mark_review_viewed(&self, year: i32) -> Result<()> {
        anyhow::ensure!((1..=9999).contains(&year), "Invalid statistics year");
        self.db.connect()?.execute(
            "INSERT OR IGNORE INTO listening_review_views(year) VALUES (?1)",
            [year],
        )?;
        Ok(())
    }

    pub fn enabled(&self) -> Result<bool> {
        Ok(self.db.connect()?.query_row(
            "SELECT enabled FROM listening_options WHERE id=1",
            [],
            |r| r.get(0),
        )?)
    }

    pub fn set_enabled(&self, enabled: bool) -> Result<()> {
        let _writer = self.db.statistics_write_lock()?;
        self.db.connect()?.execute(
            "UPDATE listening_options SET enabled=?1 WHERE id=1",
            [enabled],
        )?;
        Ok(())
    }

    pub fn dashboard(&self, period: StatisticsPeriod, year: i32) -> Result<StatisticsDashboard> {
        let today: String =
            self.db
                .connect()?
                .query_row("SELECT date('now','localtime')", [], |r| r.get(0))?;
        self.dashboard_on(period, year, &today)
    }

    /// An explicit local calendar date also makes calendar-boundary tests deterministic.
    pub fn dashboard_on(
        &self,
        period: StatisticsPeriod,
        year: i32,
        today: &str,
    ) -> Result<StatisticsDashboard> {
        let mut conn = self.db.connect().context("Open statistics database")?;
        let tx = conn.transaction()?;
        let holiday_review_viewed = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM listening_review_views WHERE year=?1)",
            [holiday_review_year(today)],
            |r| r.get(0),
        )?;
        let current_year: i32 =
            tx.query_row("SELECT CAST(strftime('%Y',?1) AS INTEGER)", [today], |r| {
                r.get(0)
            })?;
        let year = if year == 0 {
            holiday_review_year(today).unwrap_or(current_year)
        } else {
            year
        };
        anyhow::ensure!((1..=9999).contains(&year), "Invalid statistics year");
        let (enabled, detail_started_day) = tx.query_row(
            "SELECT enabled,detail_started_day FROM listening_options WHERE id=1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let (today_ms,week_ms,month_ms,year_ms,all_time_ms) = tx.query_row(
            "SELECT COALESCE(SUM(CASE WHEN day=?1 THEN listened_ms ELSE 0 END),0),
             COALESCE(SUM(CASE WHEN day BETWEEN date(?1,'-6 days') AND ?1 THEN listened_ms ELSE 0 END),0),
             COALESCE(SUM(CASE WHEN substr(day,1,7)=substr(?1,1,7) THEN listened_ms ELSE 0 END),0),
             COALESCE(SUM(CASE WHEN substr(day,1,4)=substr(?1,1,4) THEN listened_ms ELSE 0 END),0),
             COALESCE(SUM(listened_ms),0) FROM listening_days", [today],
            |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)))?;
        let week = tx.prepare("WITH RECURSIVE days(day) AS (SELECT date(?1,'-6 days') UNION ALL SELECT date(day,'+1 day') FROM days WHERE day<?1) SELECT strftime('%d.%m',days.day),COALESCE(d.listened_ms,0) FROM days LEFT JOIN listening_days d ON d.day=days.day ORDER BY days.day")?
            .query_map([today], |r| Ok((r.get(0)?,r.get(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let years = tx.prepare("SELECT CAST(substr(day,1,4) AS INTEGER),SUM(listened_ms) FROM listening_days GROUP BY substr(day,1,4) UNION SELECT ?1,0 WHERE NOT EXISTS(SELECT 1 FROM listening_days WHERE substr(day,1,4)=CAST(?1 AS TEXT)) ORDER BY 1")?
            .query_map([current_year], |r| Ok((r.get(0)?,r.get(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let months: Vec<(String,i64)> = tx.prepare("WITH RECURSIVE months(month) AS (SELECT 1 UNION ALL SELECT month+1 FROM months WHERE month<12) SELECT printf('%02d',month),COALESCE(SUM(d.listened_ms),0) FROM months LEFT JOIN listening_days d ON substr(d.day,1,7)=printf('%04d-%02d',?1,month) GROUP BY month ORDER BY month")?
            .query_map([year], |r| Ok((r.get(0)?,r.get(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let prefix = match period {
            StatisticsPeriod::Month => today[..7].to_owned(),
            StatisticsPeriod::Year => format!("{year:04}"),
            StatisticsPeriod::AllTime => String::new(),
        };
        let (top_tracks, top_artists) = rankings(&tx, &prefix, 10)?;
        let (review_tracks, review_artists) = rankings(&tx, &format!("{year:04}"), 5)?;
        let (unique_tracks,unique_artists) = tx.query_row(
            "SELECT COUNT(DISTINCT track_key),COUNT(DISTINCT NULLIF(lower(trim(artist)),'')) FROM listening_entries WHERE substr(day,1,4)=?1",
            [format!("{year:04}")], |r| Ok((r.get(0)?,r.get(1)?)))?;
        let busiest_day = tx.prepare("SELECT day,listened_ms FROM listening_days WHERE substr(day,1,4)=?1 AND listened_ms>0 ORDER BY listened_ms DESC,day LIMIT 1")?
            .query_map([format!("{year:04}")], |r| Ok((r.get(0)?,r.get(1)?)))?.next().transpose()?;
        let busiest_month = months
            .iter()
            .filter(|(_, ms)| *ms > 0)
            .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
            .cloned();
        let has_legacy_history = tx.query_row("SELECT EXISTS(SELECT 1 FROM listening_legacy) OR EXISTS(SELECT 1 FROM listening_days d WHERE d.listened_ms>COALESCE((SELECT SUM(e.listened_ms) FROM listening_entries e WHERE e.day=d.day),0))", [], |r| r.get(0))?;
        // Keep the original home podium's playable IDs and qualification rules.
        let top = tx.prepare("SELECT t.id,t.title,t.artist,COUNT(*) FROM listening_sessions s JOIN tracks t ON t.id=s.track_id WHERE s.listened_ms>=MIN(10000,MAX(1,COALESCE(t.duration_ms,20000)/2)) GROUP BY t.id ORDER BY COUNT(*) DESC,SUM(s.listened_ms) DESC,t.id LIMIT 3")?
            .query_map([], |r| Ok(TopTrack{id:r.get(0)?,title:r.get(1)?,artist:r.get(2)?,plays:r.get(3)?}))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(StatisticsDashboard {
            holiday_review_viewed,
            summary: ListeningSummary {
                today_ms,
                week,
                month_ms,
                year_ms,
                top,
            },
            enabled,
            today: today.to_owned(),
            week_ms,
            all_time_ms,
            years,
            months: months.clone(),
            top_tracks,
            top_artists,
            detail_started_day,
            has_legacy_history,
            review: YearReview {
                year,
                listened_ms: months.iter().map(|(_, ms)| ms).sum(),
                unique_tracks,
                unique_artists,
                top_tracks: review_tracks,
                top_artists: review_artists,
                busiest_day,
                busiest_month,
            },
        })
    }

    /// Persist measured audio time, never the seek position or the track duration.
    /// Calendar buckets use the listener's local date at the time of playback.
    pub fn record(&self, session: &str, track: i64, listened_ms: u64, at: i64) -> Result<()> {
        if listened_ms == 0 {
            return Ok(());
        }
        // Serialize writers sharing this library before opening their short-lived
        // SQLite connections. A busy timeout alone can starve one writer while
        // another repeatedly commits and reacquires the WAL write lock.
        let _writer = self.db.statistics_write_lock()?;
        let mut conn = self.db.connect().context("Open statistics database")?;
        // Reserve the writer before reading enabled. A deferred WAL transaction
        // cannot upgrade a stale read snapshot after another writer commits;
        // SQLite then returns BUSY immediately, bypassing the busy timeout.
        // IMMEDIATE waits here instead, before there is a snapshot to invalidate.
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .context("Begin statistics write")?;
        let enabled: bool = tx.query_row(
            "SELECT enabled FROM listening_options WHERE id=1",
            [],
            |r| r.get(0),
        )?;
        if !enabled {
            return Ok(());
        }
        tx.execute("INSERT OR IGNORE INTO listening_track_keys(track_id) SELECT id FROM tracks WHERE id=?1", [track])?;
        tx.execute(
            "INSERT INTO listening_entries(session,day,track_key,title,artist,threshold_ms,listened_ms)
             SELECT ?1,date(?2,'unixepoch','localtime'),k.track_key,t.title,trim(t.artist),
                    MIN(10000,MAX(1,COALESCE(t.duration_ms,20000)/2)),?3
             FROM tracks t JOIN listening_track_keys k ON k.track_id=t.id WHERE t.id=?4
             ON CONFLICT(session,day) DO UPDATE SET listened_ms=listening_entries.listened_ms+excluded.listened_ms",
            params![session, at, listened_ms.min(i64::MAX as u64) as i64, track],
        )?;
        tx.execute(
            "INSERT INTO listening_sessions(id,track_id,listened_ms) VALUES (?1,(SELECT id FROM tracks WHERE id=?2),?3)
             ON CONFLICT(id) DO UPDATE SET listened_ms=listening_sessions.listened_ms+excluded.listened_ms",
            params![session, track, listened_ms.min(i64::MAX as u64) as i64],
        )?;
        tx.execute(
            "INSERT INTO listening_days(day,listened_ms) VALUES (date(?1,'unixepoch','localtime'),?2)
             ON CONFLICT(day) DO UPDATE SET listened_ms=listening_days.listened_ms+excluded.listened_ms",
            params![at, listened_ms.min(i64::MAX as u64) as i64],
        )?;
        tx.commit().context("Commit statistics write")?;
        Ok(())
    }

    pub fn summary(&self) -> Result<ListeningSummary> {
        let conn = self.db.connect()?;
        let (month_ms, year_ms) = conn.query_row(
            "SELECT COALESCE(SUM(CASE WHEN substr(day,1,7)=strftime('%Y-%m','now','localtime') THEN listened_ms ELSE 0 END),0),
             COALESCE(SUM(CASE WHEN substr(day,1,4)=strftime('%Y','now','localtime') THEN listened_ms ELSE 0 END),0) FROM listening_days", [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let mut query = conn.prepare(
            "SELECT t.id,t.title,t.artist,COUNT(*) FROM listening_sessions s JOIN tracks t ON t.id=s.track_id
             WHERE s.listened_ms>=MIN(10000,MAX(1,COALESCE(t.duration_ms,20000)/2))
             GROUP BY t.id ORDER BY COUNT(*) DESC,SUM(s.listened_ms) DESC,t.id LIMIT 3",
        )?;
        let top = query
            .query_map([], |r| {
                Ok(TopTrack {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    artist: r.get(2)?,
                    plays: r.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let today_ms = conn.query_row("SELECT COALESCE(SUM(listened_ms),0) FROM listening_days WHERE day=date('now','localtime')", [], |r| r.get(0))?;
        let week = conn.prepare("WITH RECURSIVE days(day) AS (SELECT date('now','localtime','-6 days') UNION ALL SELECT date(day,'+1 day') FROM days WHERE day<date('now','localtime')) SELECT strftime('%d.%m',days.day),COALESCE(d.listened_ms,0) FROM days LEFT JOIN listening_days d ON d.day=days.day ORDER BY days.day")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(ListeningSummary {
            today_ms,
            week,
            month_ms,
            year_ms,
            top,
        })
    }
}

fn rankings(
    conn: &rusqlite::Connection,
    prefix: &str,
    limit: i64,
) -> Result<(Vec<RankedTrack>, Vec<RankedArtist>)> {
    const BASE: &str = "WITH sessions AS (
        SELECT session,track_key,MAX(title) title,MAX(artist) artist,SUM(listened_ms) ms,MAX(threshold_ms) threshold
        FROM listening_entries WHERE substr(day,1,length(?1))=?1 GROUP BY session,track_key
    ), combined AS (
        SELECT track_key,title,artist,CASE WHEN ms>=threshold THEN 1 ELSE 0 END plays,ms FROM sessions
        UNION ALL SELECT track_key,title,artist,plays,listened_ms FROM listening_legacy WHERE ?1=''
    ), tracks AS (
        SELECT track_key,MAX(title) title,MAX(artist) artist,SUM(plays) plays,SUM(ms) ms FROM combined GROUP BY track_key
    ) ";
    let tracks = conn.prepare(&format!("{BASE} SELECT title,artist,plays,ms FROM tracks WHERE plays>0 ORDER BY plays DESC,ms DESC,title,track_key LIMIT ?2"))?
        .query_map(params![prefix,limit], |r| Ok(RankedTrack{title:r.get(0)?,artist:r.get(1)?,plays:r.get(2)?,listened_ms:r.get(3)?}))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let artists = conn.prepare(&format!("{BASE} SELECT MIN(artist),SUM(plays),SUM(ms) FROM tracks WHERE trim(artist)<>'' GROUP BY lower(trim(artist)) HAVING SUM(plays)>0 ORDER BY SUM(plays) DESC,SUM(ms) DESC,MIN(artist) LIMIT ?2"))?
        .query_map(params![prefix,limit], |r| Ok(RankedArtist{artist:r.get(0)?,plays:r.get(1)?,listened_ms:r.get(2)?}))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok((tracks, artists))
}

/// Excludes paused time and seek jumps; natural endings may reset rodio's position.
#[derive(Default)]
pub struct ListeningMeter {
    position_ms: u64,
}
impl ListeningMeter {
    pub fn reset_position(&mut self, position_ms: u64) {
        self.position_ms = position_ms;
    }
    pub fn sample(
        &mut self,
        position_ms: u64,
        elapsed_ms: u64,
        paused: bool,
        ended: bool,
        duration_ms: Option<u64>,
    ) -> u64 {
        let advance = if ended {
            duration_ms
                .map(|duration| duration.saturating_sub(self.position_ms))
                .unwrap_or(elapsed_ms)
        } else {
            position_ms.saturating_sub(self.position_ms)
        };
        self.position_ms = position_ms;
        if paused { 0 } else { advance.min(elapsed_ms) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{models::NewTrack, repositories::TrackRepository};

    #[test]
    fn recording_waits_for_an_existing_writer_without_losing_listening_time() {
        let root = tempfile::tempdir().unwrap();
        let db = Database::open(root.path()).unwrap();
        let track = fixture(&db, "Contended", "Artist");
        let mut connection = db.connect().unwrap();
        let writer = connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).unwrap();
        writer.execute("UPDATE listening_options SET enabled=1 WHERE id=1", []).unwrap();
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        let service = StatisticsService::new(db.clone());
        let worker = std::thread::spawn(move || {
            started_tx.send(()).unwrap();
            done_tx.send(service.record("contended", track, 1234, 1735689600)).unwrap();
        });
        started_rx.recv().unwrap();
        let early = done_rx.recv_timeout(std::time::Duration::from_millis(150));
        writer.commit().unwrap();
        assert!(matches!(early, Err(std::sync::mpsc::RecvTimeoutError::Timeout)),
            "statistics must wait for the writer instead of failing a read-to-write upgrade: {early:?}");
        done_rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap().unwrap();
        worker.join().unwrap();
        for table in ["listening_sessions", "listening_entries", "listening_days"] {
            let total: i64 = connection.query_row(&format!("SELECT SUM(listened_ms) FROM {table}"), [], |r| r.get(0)).unwrap();
            assert_eq!(total, 1234, "{table} must commit exactly once");
        }
    }

    #[test]
    fn concurrent_recording_preserves_every_increment_and_session() {
        let root = tempfile::tempdir().unwrap();
        let db = Database::open(root.path()).unwrap();
        let track = fixture(&db, "Concurrent", "Artist");
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(4));
        let workers: Vec<_> = (0..4).map(|index| {
            let service = StatisticsService::new(db.clone());
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                barrier.wait();
                for _ in 0..25 {
                    service.record(&format!("session-{index}"), track, 1000, 1735689600).unwrap();
                }
            })
        }).collect();
        for worker in workers { worker.join().unwrap(); }
        let conn = db.connect().unwrap();
        let sessions: i64 = conn.query_row("SELECT COUNT(*) FROM listening_sessions", [], |r| r.get(0)).unwrap();
        assert_eq!(sessions, 4);
        for table in ["listening_sessions", "listening_entries", "listening_days"] {
            let total: i64 = conn.query_row(&format!("SELECT SUM(listened_ms) FROM {table}"), [], |r| r.get(0)).unwrap();
            assert_eq!(total, 100_000, "lost or duplicated time in {table}");
        }
    }
    fn fixture(db: &Database, title: &str, artist: &str) -> i64 {
        TrackRepository::new(db.clone())
            .insert(&NewTrack {
                title: title.into(),
                artist: artist.into(),
                source_url: None,
                file_path: format!("audio/{title}.wav"),
                duration_ms: Some(20000),
            })
            .unwrap()
            .id
    }
    fn local_timestamp(db: &Database, date: &str) -> i64 {
        db.connect()
            .unwrap()
            .query_row(
                "SELECT unixepoch(?1,'utc')",
                [format!("{date} 12:00:00")],
                |r| r.get(0),
            )
            .unwrap()
    }
    #[test]
    fn holiday_window_includes_only_december_30_through_january_7() {
        for (date, expected) in [
            ("2025-12-29", None),
            ("2025-12-30", Some(2025)),
            ("2025-12-31", Some(2025)),
            ("2026-01-01", Some(2025)),
            ("2026-01-07", Some(2025)),
            ("2026-01-08", None),
        ] {
            assert_eq!(holiday_review_year(date), expected);
        }
    }
    #[test]
    fn viewed_review_is_remembered_across_restart_and_year_boundary_but_not_next_season() {
        let root = tempfile::tempdir().unwrap();
        let stats = StatisticsService::new(Database::open(root.path()).unwrap());
        assert!(
            !stats
                .dashboard_on(StatisticsPeriod::AllTime, 0, "2025-12-30")
                .unwrap()
                .holiday_review_viewed
        );
        stats.mark_review_viewed(2025).unwrap();
        stats.mark_review_viewed(2025).unwrap();
        let reopened = StatisticsService::new(Database::open(root.path()).unwrap());
        for date in ["2025-12-30", "2026-01-01", "2026-01-07"] {
            assert!(
                reopened
                    .dashboard_on(StatisticsPeriod::AllTime, 0, date)
                    .unwrap()
                    .holiday_review_viewed
            );
        }
        assert!(
            !reopened
                .dashboard_on(StatisticsPeriod::AllTime, 0, "2026-12-30")
                .unwrap()
                .holiday_review_viewed
        );
    }
    #[test]
    fn one_session_across_midnight_is_one_lifetime_play_and_keeps_both_days() {
        let root = tempfile::tempdir().unwrap();
        let db = Database::open(root.path()).unwrap();
        let id = fixture(&db, "Midnight", "Artist");
        let stats = StatisticsService::new(db.clone());
        stats
            .record("midnight", id, 6000, local_timestamp(&db, "2025-12-31"))
            .unwrap();
        stats
            .record("midnight", id, 6000, local_timestamp(&db, "2026-01-01"))
            .unwrap();
        let all = stats
            .dashboard_on(StatisticsPeriod::AllTime, 2025, "2026-01-01")
            .unwrap();
        assert_eq!(all.top_tracks[0].plays, 1);
        assert_eq!(all.all_time_ms, 12000);
        assert_eq!(all.review.listened_ms, 6000);
        assert_eq!(all.summary.today_ms, 6000);
    }
    #[test]
    fn detailed_history_filters_periods_survives_restart_deletion_and_disabled_collection() {
        let root = tempfile::tempdir().unwrap();
        let db = Database::open(root.path()).unwrap();
        let a = fixture(&db, "First", "Artist A");
        let b = fixture(&db, "Second", "Artist B");
        let stats = StatisticsService::new(db.clone());
        for (session, track, ms, date) in [
            ("old", a, 20000, "2024-06-15"),
            ("winter", a, 30000, "2025-01-10"),
            ("year-end", b, 40000, "2025-12-30"),
            ("new", b, 15000, "2026-01-01"),
        ] {
            stats
                .record(session, track, ms, local_timestamp(&db, date))
                .unwrap();
        }
        let d = stats
            .dashboard_on(StatisticsPeriod::Year, 0, "2026-01-07")
            .unwrap();
        assert_eq!(d.review.year, 2025);
        assert_eq!(d.review.listened_ms, 70000);
        assert_eq!(d.review.unique_tracks, 2);
        assert_eq!(d.review.unique_artists, 2);
        assert_eq!(d.review.top_tracks[0].title, "Second");
        assert_eq!(d.review.busiest_day, Some(("2025-12-30".into(), 40000)));
        assert_eq!(d.review.busiest_month, Some(("12".into(), 40000)));
        assert_eq!(d.all_time_ms, 105000);
        assert_eq!(d.week_ms, 15000);
        assert_eq!(d.summary.year_ms, 15000);
        assert_eq!(d.months.len(), 12);
        assert_eq!(d.years, vec![(2024, 20000), (2025, 70000), (2026, 15000)]);
        let month = stats
            .dashboard_on(StatisticsPeriod::Month, 2025, "2026-01-07")
            .unwrap();
        assert_eq!(month.top_tracks.len(), 1);
        assert_eq!(month.top_tracks[0].plays, 1);
        stats.set_enabled(false).unwrap();
        stats
            .record("off", a, 90000, local_timestamp(&db, "2026-01-07"))
            .unwrap();
        let reopened = StatisticsService::new(Database::open(root.path()).unwrap());
        assert!(!reopened.enabled().unwrap());
        assert_eq!(
            reopened
                .dashboard_on(StatisticsPeriod::AllTime, 2025, "2026-01-07")
                .unwrap()
                .all_time_ms,
            105000
        );
        stats.set_enabled(true).unwrap();
        stats
            .record("resume", a, 10000, local_timestamp(&db, "2026-01-07"))
            .unwrap();
        TrackRepository::new(db.clone()).delete(a).unwrap();
        let replacement = fixture(&db, "Replacement", "Other artist");
        stats
            .record(
                "replacement",
                replacement,
                10000,
                local_timestamp(&db, "2026-01-07"),
            )
            .unwrap();
        let all = reopened
            .dashboard_on(StatisticsPeriod::AllTime, 2025, "2026-01-07")
            .unwrap();
        assert_eq!(all.all_time_ms, 125000);
        assert_eq!(all.top_tracks.len(), 3);
        assert_eq!(
            all.top_tracks
                .iter()
                .find(|t| t.title == "First")
                .unwrap()
                .plays,
            3
        );
        assert_eq!(all.top_artists.len(), 3);
    }
    #[test]
    fn migration_preserves_legacy_totals_and_lifetime_top_without_inventing_dates() {
        let root = tempfile::tempdir().unwrap();
        let db = Database::open(root.path()).unwrap();
        let id = fixture(&db, "Legacy", "Artist");
        let conn = db.connect().unwrap();
        conn.execute(
            "INSERT INTO listening_sessions VALUES ('legacy',?1,20000)",
            [id],
        )
        .unwrap();
        conn.execute("INSERT INTO listening_days VALUES ('2020-12-31',20000)", [])
            .unwrap();
        conn.pragma_update(None, "user_version", 6).unwrap();
        drop(conn);
        let db = Database::open(root.path()).unwrap();
        let stats = StatisticsService::new(db.clone());
        stats
            .record("current", id, 10000, local_timestamp(&db, "2026-01-02"))
            .unwrap();
        let all = stats
            .dashboard_on(StatisticsPeriod::AllTime, 2020, "2026-01-02")
            .unwrap();
        assert_eq!(all.top_tracks[0].plays, 2);
        assert_eq!(all.all_time_ms, 30000);
        assert_eq!(all.review.listened_ms, 20000);
        assert!(all.review.top_tracks.is_empty());
        assert!(all.has_legacy_history);
        let reopened = StatisticsService::new(Database::open(root.path()).unwrap())
            .dashboard_on(StatisticsPeriod::AllTime, 2020, "2026-01-02")
            .unwrap();
        assert!(all == reopened);
    }
    #[test]
    fn meter_ignores_pauses_and_seeks_and_limits_natural_end() {
        let mut meter = ListeningMeter::default();
        assert_eq!(meter.sample(500, 500, false, false, Some(1000)), 500);
        assert_eq!(meter.sample(500, 500, true, false, Some(1000)), 0);
        meter.reset_position(900);
        assert_eq!(meter.sample(0, 500, false, true, Some(1000)), 100);
        meter.reset_position(0);
        assert_eq!(meter.sample(80000, 100, false, false, None), 100);
    }
    #[test]
    fn statistics_persist_rank_sessions_filter_calendar_and_keep_deleted_time() {
        let root = tempfile::tempdir().unwrap();
        let db = Database::open(root.path()).unwrap();
        let repo = TrackRepository::new(db.clone());
        let id = repo
            .insert(&NewTrack {
                title: "Track".into(),
                artist: "Artist".into(),
                source_url: None,
                file_path: "audio/test.wav".into(),
                duration_ms: Some(20000),
            })
            .unwrap()
            .id;
        let stats = StatisticsService::new(db.clone());
        let now: i64 = db
            .connect()
            .unwrap()
            .query_row("SELECT unixepoch('now')", [], |r| r.get(0))
            .unwrap();
        stats.record("one", id, 5000, now).unwrap();
        assert!(stats.summary().unwrap().top.is_empty());
        stats.record("one", id, 6000, now).unwrap();
        stats.record("two", id, 10000, now).unwrap();
        stats.record("old", id, 10000, 946684800).unwrap();
        let summary = StatisticsService::new(Database::open(root.path()).unwrap())
            .summary()
            .unwrap();
        assert_eq!(summary.today_ms, 21000);
        assert_eq!(summary.week.len(), 7);
        assert_eq!(summary.week.last().unwrap().1, 21000);
        assert_eq!(summary.week.iter().map(|(_, ms)| *ms).sum::<i64>(), 21000);
        assert_eq!(summary.month_ms, 21000);
        assert_eq!(summary.year_ms, 21000);
        assert_eq!(summary.top[0].plays, 3);
        repo.delete(id).unwrap();
        let summary = stats.summary().unwrap();
        assert_eq!(summary.month_ms, 21000);
        assert!(summary.top.is_empty());
    }
}
