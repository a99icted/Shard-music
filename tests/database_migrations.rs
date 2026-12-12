use rusqlite::{Connection, types::Value};
use shard::{
    db::Database,
    statistics::{StatisticsPeriod, StatisticsService},
};

fn old_library() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let conn = Connection::open(root.path().join("library.sqlite3")).unwrap();
    conn.execute_batch(include_str!("fixtures/schema-v6.sql"))
        .unwrap();
    conn.execute_batch(
        "INSERT INTO tracks(id,title,artist,file_path,duration_ms) VALUES
            (1,'Legacy track','Artist','audio/one.wav',20000),
            (2,'Short track','Other','audio/two.wav',8000);
         INSERT INTO playlists(id,name) VALUES (1,'Saved playlist');
         INSERT INTO playlist_tracks VALUES (1,1,0),(1,2,1);
         INSERT INTO favorites(track_id) VALUES (1);
         INSERT INTO ignored_tracks VALUES (2);
         INSERT INTO playlist_appearance(playlist_id,cover_path,header_color) VALUES (1,'cover.png',123);
         INSERT INTO listening_sessions VALUES ('first',1,11000),('second',1,10000),('short',2,4000),('partial',2,1000),('deleted',NULL,9000);
         INSERT INTO listening_days VALUES ('2024-12-31',25000),('2025-01-01',10000);
         PRAGMA user_version=6;",
    ).unwrap();
    std::fs::create_dir(root.path().join("audio")).unwrap();
    std::fs::write(root.path().join("audio/one.wav"), b"audio sentinel").unwrap();
    std::fs::write(
        root.path().join("settings.json"),
        br#"{"volume":0.3,"language":"Russian"}"#,
    )
    .unwrap();
    root
}

fn table_snapshot(conn: &Connection, table: &str) -> Vec<Vec<Value>> {
    let mut statement = conn
        .prepare(&format!("SELECT * FROM {table} ORDER BY rowid"))
        .unwrap();
    let columns = statement.column_count();
    statement
        .query_map([], |row| (0..columns).map(|index| row.get(index)).collect())
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

#[test]
fn real_v6_schema_upgrades_without_changing_existing_library_or_double_counting_history() {
    let root = old_library();
    let old = Connection::open(root.path().join("library.sqlite3")).unwrap();
    let tables = [
        "tracks",
        "playlists",
        "playlist_tracks",
        "favorites",
        "ignored_tracks",
        "playlist_appearance",
        "listening_sessions",
        "listening_days",
    ];
    let before: Vec<_> = tables
        .iter()
        .map(|table| table_snapshot(&old, table))
        .collect();
    assert_eq!(
        old.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name='listening_entries'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    drop(old);
    let settings = std::fs::read(root.path().join("settings.json")).unwrap();
    let db = Database::open(root.path()).unwrap();
    let conn = db.connect().unwrap();
    assert_eq!(
        conn.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        8
    );
    for (table, expected) in tables.iter().zip(&before) {
        assert_eq!(&table_snapshot(&conn, table), expected, "{table}");
    }
    assert_eq!(
        conn.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "ok"
    );
    assert!(
        !conn
            .prepare("PRAGMA foreign_key_check")
            .unwrap()
            .exists([])
            .unwrap()
    );
    assert_eq!(
        std::fs::read(root.path().join("settings.json")).unwrap(),
        settings
    );
    assert_eq!(
        std::fs::read(root.path().join("audio/one.wav")).unwrap(),
        b"audio sentinel"
    );
    let stats = StatisticsService::new(db);
    let summary = stats
        .dashboard_on(StatisticsPeriod::AllTime, 2024, "2025-01-01")
        .unwrap();
    assert_eq!(summary.all_time_ms, 35000); // Includes time for deleted tracks.
    assert_eq!(summary.top_tracks[0].title, "Legacy track");
    assert_eq!(summary.top_tracks[0].plays, 2);
    assert_eq!(summary.top_tracks[1].plays, 1); // Short-track qualification is retained.
    assert_eq!(summary.review.listened_ms, 25000);
    assert!(summary.review.top_tracks.is_empty()); // No invented historical dates.
    for _ in 0..3 {
        let reopened = StatisticsService::new(Database::open(root.path()).unwrap());
        assert!(
            summary
                == reopened
                    .dashboard_on(StatisticsPeriod::AllTime, 2024, "2025-01-01")
                    .unwrap()
        );
    }
    stats.record("new", 1, 10000, 1735732800).unwrap();
    let summary = stats
        .dashboard_on(StatisticsPeriod::AllTime, 2024, "2025-01-01")
        .unwrap();
    assert_eq!(summary.all_time_ms, 45000);
    assert_eq!(summary.top_tracks[0].plays, 3);
}

#[test]
fn failed_migration_keeps_v6_and_rolls_back_new_tables() {
    let root = old_library();
    let conn = Connection::open(root.path().join("library.sqlite3")).unwrap();
    let before = table_snapshot(&conn, "listening_sessions");
    // Simulate a failing write during migration; the original schema stays intact.
    conn.execute_batch("CREATE TABLE listening_legacy(track_key TEXT PRIMARY KEY,title TEXT,artist TEXT,plays INTEGER,listened_ms INTEGER);
        CREATE TRIGGER fail_migration BEFORE INSERT ON listening_legacy BEGIN SELECT RAISE(ABORT,'simulated migration write failure'); END;").unwrap();
    assert!(Database::open(root.path()).is_err());
    assert_eq!(
        conn.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        6
    );
    assert_eq!(table_snapshot(&conn, "listening_sessions"), before);
    assert_eq!(
        conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name='listening_entries'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    conn.execute("DROP TABLE listening_legacy", []).unwrap();
    assert!(Database::open(root.path()).is_ok());
}

#[test]
fn reopening_current_library_does_not_need_the_active_writer() {
    let root = tempfile::tempdir().unwrap();
    let db = Database::open(root.path()).unwrap();
    let mut conn = db.connect().unwrap();
    let writer = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .unwrap();
    writer
        .execute(
            "INSERT INTO playlists(name) VALUES ('Pending download')",
            [],
        )
        .unwrap();
    // Hold the writer until open returns: reapplying the schema here would
    // time out with "database is locked".
    let reopened = Database::open(root.path()).unwrap();
    let count: i64 = reopened
        .connect()
        .unwrap()
        .query_row("SELECT COUNT(*) FROM playlists", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 0);
    writer.commit().unwrap();
    assert_eq!(
        reopened
            .connect()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM playlists", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
}
