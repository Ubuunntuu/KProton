//! KProton local compatibility database (SQLite).
//!
//! The database ships EMPTY. KProton does not invent compatibility data. Rows come from:
//! * `verified_test` — must reference a recorded `test_runs` row with a log
//!   (enforced by a CHECK constraint), i.e. a reproducible test;
//! * `developer`     — imported developer declarations;
//! * `community`     — user-submitted, explicitly unverified.
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const STATUSES: &[&str] = &["fully_supported", "supported_with_developer_configuration", "partially_supported", "unsupported", "unknown"];

/// Ordered migrations; index+1 == schema version (PRAGMA user_version).
const MIGRATIONS: &[&str] = &[
    // v1
    r#"
    CREATE TABLE games (
        id          INTEGER PRIMARY KEY,
        steam_appid INTEGER UNIQUE,
        name        TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 256),
        created_at  INTEGER NOT NULL DEFAULT (unixepoch())
    );
    CREATE TABLE test_runs (
        id          INTEGER PRIMARY KEY,
        game_id     INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
        profile_id  TEXT,
        runtime     TEXT,
        started_at  INTEGER NOT NULL,
        finished_at INTEGER,
        exit_code   INTEGER,
        log_path    TEXT NOT NULL,
        outcome     TEXT NOT NULL CHECK (outcome IN ('pass','fail','inconclusive')),
        notes       TEXT
    );
    CREATE TABLE reports (
        id          INTEGER PRIMARY KEY,
        game_id     INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
        source      TEXT NOT NULL CHECK (source IN ('verified_test','developer','community')),
        status      TEXT NOT NULL CHECK (status IN ('fully_supported','supported_with_developer_configuration','partially_supported','unsupported','unknown')),
        anticheat   TEXT,
        runtime     TEXT,
        distro      TEXT,
        kernel      TEXT,
        gpu         TEXT,
        gpu_driver  TEXT,
        notes       TEXT NOT NULL CHECK (length(notes) BETWEEN 1 AND 4096),
        evidence    TEXT,
        test_run_id INTEGER REFERENCES test_runs(id) ON DELETE CASCADE,
        created_at  INTEGER NOT NULL DEFAULT (unixepoch()),
        CHECK (source <> 'verified_test' OR test_run_id IS NOT NULL)
    );
    CREATE TABLE known_issues (
        id          INTEGER PRIMARY KEY,
        game_id     INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
        description TEXT NOT NULL,
        workaround  TEXT,
        created_at  INTEGER NOT NULL DEFAULT (unixepoch())
    );
    CREATE INDEX reports_game ON reports(game_id, created_at);
    CREATE INDEX test_runs_game ON test_runs(game_id);
    "#,
];

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("sqlite: {0}")] Sql(#[from] rusqlite::Error),
    #[error("invalid: {0}")] Invalid(String),
    #[error("database schema v{0} is newer than this KProton (v{1})")] TooNew(i64, i64),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NewReport {
    pub steam_appid: u32,
    pub game_name: String,
    /// "community" or "developer" via this API; verified tests go through `record_test`.
    pub source: String,
    pub status: String,
    #[serde(default)] pub anticheat: Option<String>,
    #[serde(default)] pub runtime: Option<String>,
    #[serde(default)] pub distro: Option<String>,
    #[serde(default)] pub kernel: Option<String>,
    #[serde(default)] pub gpu: Option<String>,
    #[serde(default)] pub gpu_driver: Option<String>,
    pub notes: String,
    #[serde(default)] pub evidence: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NewTestRun {
    pub steam_appid: u32,
    pub game_name: String,
    pub profile_id: Option<String>,
    pub runtime: Option<String>,
    pub started_at: i64,
    pub finished_at: Option<i64>,
    pub exit_code: Option<i32>,
    pub log_path: String,
    pub outcome: String,
    pub status: String,
    pub anticheat: Option<String>,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Report {
    pub id: i64,
    pub source: String,
    pub status: String,
    pub anticheat: Option<String>,
    pub runtime: Option<String>,
    pub distro: Option<String>,
    pub kernel: Option<String>,
    pub gpu: Option<String>,
    pub gpu_driver: Option<String>,
    pub notes: String,
    pub evidence: Option<String>,
    pub test_run_id: Option<i64>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Summary {
    pub steam_appid: u32,
    /// Status from the highest-precedence source's most recent report.
    pub status: String,
    pub source: Option<String>,
    pub verified: usize,
    pub developer: usize,
    pub community: usize,
}

pub struct Db { conn: Connection }

fn bad(m: &str) -> DbError { DbError::Invalid(m.into()) }

impl Db {
    pub fn open(path: &Path) -> Result<Self, DbError> {
        if let Some(d) = path.parent() { std::fs::create_dir_all(d).map_err(|e| DbError::Invalid(e.to_string()))?; }
        Self::init(Connection::open(path)?)
    }
    pub fn open_in_memory() -> Result<Self, DbError> { Self::init(Connection::open_in_memory()?) }

    fn init(conn: Connection) -> Result<Self, DbError> {
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.busy_timeout(std::time::Duration::from_secs(2))?;
        let mut db = Self { conn };
        db.migrate()?;
        Ok(db)
    }

    pub fn schema_version(&self) -> Result<i64, DbError> { Ok(self.conn.pragma_query_value(None, "user_version", |r| r.get(0))?) }

    fn migrate(&mut self) -> Result<(), DbError> {
        let cur = self.schema_version()?;
        let target = MIGRATIONS.len() as i64;
        if cur > target { return Err(DbError::TooNew(cur, target)); }
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(cur as usize) {
            let tx = self.conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", (i + 1) as i64)?;
            tx.commit()?;
        }
        Ok(())
    }

    fn game_id(&self, appid: u32, name: &str) -> Result<i64, DbError> {
        if name.trim().is_empty() || name.len() > 256 { return Err(bad("game name must be 1-256 chars")); }
        self.conn.execute("INSERT INTO games(steam_appid, name) VALUES (?1, ?2) ON CONFLICT(steam_appid) DO UPDATE SET name = excluded.name", params![appid, name])?;
        Ok(self.conn.query_row("SELECT id FROM games WHERE steam_appid = ?1", [appid], |r| r.get(0))?)
    }

    fn check_status(s: &str) -> Result<(), DbError> { if STATUSES.contains(&s) { Ok(()) } else { Err(bad("unknown status")) } }

    pub fn add_report(&self, r: &NewReport) -> Result<i64, DbError> {
        if !matches!(r.source.as_str(), "community" | "developer") {
            return Err(bad("source must be 'community' or 'developer'; verified tests are recorded with record_test"));
        }
        Self::check_status(&r.status)?;
        if r.notes.trim().is_empty() { return Err(bad("notes are required")); }
        let g = self.game_id(r.steam_appid, &r.game_name)?;
        self.conn.execute(
            "INSERT INTO reports(game_id, source, status, anticheat, runtime, distro, kernel, gpu, gpu_driver, notes, evidence) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
            params![g, r.source, r.status, r.anticheat, r.runtime, r.distro, r.kernel, r.gpu, r.gpu_driver, r.notes, r.evidence])?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Record a test run and its derived verified report atomically. The log
    /// file must exist: a verified claim without its evidence is refused.
    pub fn record_test(&mut self, t: &NewTestRun) -> Result<i64, DbError> {
        Self::check_status(&t.status)?;
        if !matches!(t.outcome.as_str(), "pass" | "fail" | "inconclusive") { return Err(bad("bad outcome")); }
        if !Path::new(&t.log_path).is_file() { return Err(bad("test log file does not exist")); }
        let g = self.game_id(t.steam_appid, &t.game_name)?;
        let tx = self.conn.transaction()?;
        tx.execute("INSERT INTO test_runs(game_id, profile_id, runtime, started_at, finished_at, exit_code, log_path, outcome, notes) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![g, t.profile_id, t.runtime, t.started_at, t.finished_at, t.exit_code, t.log_path, t.outcome, t.notes])?;
        let run = tx.last_insert_rowid();
        tx.execute("INSERT INTO reports(game_id, source, status, anticheat, runtime, notes, evidence, test_run_id) VALUES (?1,'verified_test',?2,?3,?4,?5,?6,?7)",
            params![g, t.status, t.anticheat, t.runtime, t.notes, t.log_path, run])?;
        tx.commit()?;
        Ok(run)
    }

    pub fn reports(&self, appid: u32) -> Result<Vec<Report>, DbError> {
        let mut st = self.conn.prepare_cached(
            "SELECT r.id, source, status, anticheat, runtime, distro, kernel, gpu, gpu_driver, notes, evidence, test_run_id, r.created_at
             FROM reports r JOIN games g ON g.id = r.game_id WHERE g.steam_appid = ?1 ORDER BY r.created_at DESC, r.id DESC")?;
        let rows = st.query_map([appid], |r| Ok(Report {
            id: r.get(0)?, source: r.get(1)?, status: r.get(2)?, anticheat: r.get(3)?, runtime: r.get(4)?, distro: r.get(5)?,
            kernel: r.get(6)?, gpu: r.get(7)?, gpu_driver: r.get(8)?, notes: r.get(9)?, evidence: r.get(10)?, test_run_id: r.get(11)?, created_at: r.get(12)?,
        }))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn summary(&self, appid: u32) -> Result<Summary, DbError> {
        let reps = self.reports(appid)?;
        let count = |s: &str| reps.iter().filter(|r| r.source == s).count();
        let best = ["verified_test", "developer", "community"].iter().find_map(|s| reps.iter().find(|r| r.source == *s));
        Ok(Summary {
            steam_appid: appid,
            status: best.map(|r| r.status.clone()).unwrap_or_else(|| "unknown".into()),
            source: best.map(|r| r.source.clone()),
            verified: count("verified_test"), developer: count("developer"), community: count("community"),
        })
    }

    pub fn delete_report(&self, id: i64) -> Result<bool, DbError> {
        Ok(self.conn.execute("DELETE FROM reports WHERE id = ?1 AND source <> 'verified_test'", [id])? > 0)
    }

    pub fn game_name(&self, appid: u32) -> Result<Option<String>, DbError> {
        Ok(self.conn.query_row("SELECT name FROM games WHERE steam_appid = ?1", [appid], |r| r.get(0)).optional()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rep(source: &str, status: &str) -> NewReport {
        NewReport { steam_appid: 730, game_name: "CS2".into(), source: source.into(), status: status.into(), anticheat: None,
            runtime: None, distro: None, kernel: None, gpu: None, gpu_driver: None, notes: "n".into(), evidence: None }
    }
    #[test]
    fn migrates_and_is_idempotent() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("db/compat.sqlite");
        assert_eq!(Db::open(&p).unwrap().schema_version().unwrap(), MIGRATIONS.len() as i64);
        assert_eq!(Db::open(&p).unwrap().schema_version().unwrap(), MIGRATIONS.len() as i64);
    }
    #[test]
    fn refuses_newer_schema() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("c.sqlite");
        Connection::open(&p).unwrap().pragma_update(None, "user_version", 99).unwrap();
        assert!(matches!(Db::open(&p), Err(DbError::TooNew(99, _))));
    }
    #[test]
    fn empty_is_unknown() {
        let db = Db::open_in_memory().unwrap();
        let s = db.summary(730).unwrap();
        assert_eq!((s.status.as_str(), s.source), ("unknown", None));
    }
    #[test]
    fn precedence_and_validation() {
        let mut db = Db::open_in_memory().unwrap();
        db.add_report(&rep("community", "fully_supported")).unwrap();
        assert_eq!(db.summary(730).unwrap().source.as_deref(), Some("community"));
        assert!(db.add_report(&rep("verified_test", "fully_supported")).is_err());
        assert!(db.add_report(&rep("community", "works")).is_err());
        let mut r = rep("community", "unknown"); r.notes = " ".into(); assert!(db.add_report(&r).is_err());
        // verified test needs an existing log
        let d = tempfile::tempdir().unwrap();
        let mut t = NewTestRun { steam_appid: 730, game_name: "CS2".into(), profile_id: None, runtime: Some("native".into()), started_at: 1, finished_at: Some(2),
            exit_code: Some(0), log_path: d.path().join("missing.log").display().to_string(), outcome: "pass".into(), status: "partially_supported".into(), anticheat: None, notes: "menu ok".into() };
        assert!(db.record_test(&t).is_err());
        std::fs::write(d.path().join("t.log"), "log").unwrap();
        t.log_path = d.path().join("t.log").display().to_string();
        db.record_test(&t).unwrap();
        let s = db.summary(730).unwrap();
        assert_eq!((s.status.as_str(), s.source.as_deref(), s.verified, s.community), ("partially_supported", Some("verified_test"), 1, 1));
        // verified reports cannot be deleted through delete_report
        let vid = db.reports(730).unwrap().iter().find(|r| r.source == "verified_test").unwrap().id;
        assert!(!db.delete_report(vid).unwrap());
    }
    #[test]
    fn sql_constraint_blocks_direct_verified_insert() {
        let db = Db::open_in_memory().unwrap();
        db.conn.execute("INSERT INTO games(steam_appid,name) VALUES (1,'x')", []).unwrap();
        assert!(db.conn.execute("INSERT INTO reports(game_id,source,status,notes) VALUES (1,'verified_test','fully_supported','x')", []).is_err());
    }
}
