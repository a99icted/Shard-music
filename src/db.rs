use anyhow::{Context, Result, bail};
use rusqlite::Connection;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

#[derive(Clone, Debug)]
pub struct Database {
    root: PathBuf,
    statistics_writer: Arc<Mutex<()>>,
}

impl Database {
    pub fn open(root: impl AsRef<Path>) -> Result<Self> {
        let root = root.as_ref().to_path_buf();
        std::fs::create_dir_all(root.join("audio"))?;
        std::fs::create_dir_all(root.join("staging"))?;
        let db = Self {
            root,
            statistics_writer: Arc::new(Mutex::new(())),
        };
        let mut conn = db.connect()?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version > 8 {
            bail!("База данных создана более новой версией Shard");
        }
        // LAN sync may reopen the current library while playback or a download
        // owns the WAL writer. Do not rewrite the schema on every open.
        if version == 8 {
            return Ok(db);
        }
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        // Another opener may have migrated while we waited for the writer.
        let version: i64 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version > 8 {
            bail!("База данных создана более новой версией Shard");
        }
        tx.execute_batch(include_str!("schema.sql"))?;
        if version < 7 {
            // Old sessions have no date. Preserve their lifetime ranking without
            // assigning invented calendar dates or counting them twice on reopen.
            tx.execute_batch(
                "INSERT OR IGNORE INTO listening_track_keys(track_id) SELECT id FROM tracks;
                 INSERT OR IGNORE INTO listening_legacy(track_key,title,artist,plays,listened_ms)
                 SELECT k.track_key,t.title,t.artist,
                    SUM(s.listened_ms>=MIN(10000,MAX(1,COALESCE(t.duration_ms,20000)/2))),
                    SUM(s.listened_ms)
                 FROM listening_sessions s JOIN tracks t ON t.id=s.track_id
                 JOIN listening_track_keys k ON k.track_id=t.id GROUP BY t.id;",
            )?;
        }
        tx.pragma_update(None, "user_version", 8)?;
        tx.commit()?;
        Ok(db)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn statistics_write_lock(&self) -> Result<MutexGuard<'_, ()>> {
        self.statistics_writer
            .lock()
            .map_err(|_| anyhow::anyhow!("Statistics writer lock was poisoned"))
    }

    pub fn connect(&self) -> Result<Connection> {
        let conn = Connection::open(self.root.join("library.sqlite3"))
            .context("Не удалось открыть SQLite")?;
        conn.busy_timeout(Duration::from_secs(5))?;
        // SQLite requires this on EVERY connection, not just at initialization.
        conn.pragma_update(None, "foreign_keys", true)?;
        Ok(conn)
    }
}
