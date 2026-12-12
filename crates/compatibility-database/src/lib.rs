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
    // v2: imported reports, verification decoupled from test execution
    r#"
    ALTER TABLE reports ADD COLUMN origin TEXT NOT NULL DEFAULT 'local' CHECK (origin IN ('local','imported'));
    ALTER TABLE reports ADD COLUMN signer TEXT;
    ALTER TABLE reports ADD COLUMN origin_id INTEGER;
    ALTER TABLE reports ADD COLUMN original_source TEXT;
    ALTER TABLE test_runs ADD COLUMN result_json TEXT;
    CREATE UNIQUE INDEX reports_import_dedup ON reports(signer, origin_id) WHERE origin = 'imported';
    -- Reports received from other people are never "verified" here, whatever they were at the source.
    CREATE TRIGGER reports_import_is_community BEFORE INSERT ON reports
      WHEN NEW.origin = 'imported' AND (NEW.source <> 'community' OR NEW.signer IS NULL)
      BEGIN SELECT RAISE(ABORT, 'imported reports must be signed community reports'); END;
    "#,
];

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("sqlite: {0}")] Sql(#[from] rusqlite::Error),
    #[error("invalid: {0}")] Invalid(String),
    #[error("database schema v{0} is newer than this KProton (v{1})")] TooNew(i64, i64),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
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
    pub notes: String,
    /// Machine-readable harness result (stored verbatim).
    #[serde(default)]
    pub result_json: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TestRun {
    pub id: i64,
    pub steam_appid: u32,
    pub profile_id: Option<String>,
    pub runtime: Option<String>,
    pub started_at: i64,
    pub finished_at: Option<i64>,
    pub exit_code: Option<i32>,
    pub log_path: String,
    pub outcome: String,
    pub notes: Option<String>,
    /// Report id if a human has verified (assessed) this run.
    pub verified_report: Option<i64>,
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
    pub origin: String,
    /// Hex ed25519 public key of the signer, for imported reports.
    pub signer: Option<String>,
    /// For imported reports: what the source machine called it (e.g. "verified_test").
    pub original_source: Option<String>,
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
    pub imported: usize,
}

pub struct Db { conn: Connection }

pub mod bundle;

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

    /// Record an executed test run (automated harness output). The log file must
    /// exist. A run is evidence only; it does not by itself claim a status.
    pub fn record_run(&self, t: &NewTestRun) -> Result<i64, DbError> {
        if !matches!(t.outcome.as_str(), "pass" | "fail" | "inconclusive") { return Err(bad("bad outcome")); }
        if !Path::new(&t.log_path).is_file() { return Err(bad("test log file does not exist")); }
        let g = self.game_id(t.steam_appid, &t.game_name)?;
        self.conn.execute("INSERT INTO test_runs(game_id, profile_id, runtime, started_at, finished_at, exit_code, log_path, outcome, notes, result_json) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![g, t.profile_id, t.runtime, t.started_at, t.finished_at, t.exit_code, t.log_path, t.outcome, t.notes, t.result_json])?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Turn a recorded run into a verified report: a human assessed what the run
    /// showed. The run's log must still exist. One verification per run.
    pub fn verify_run(&self, run_id: i64, status: &str, anticheat: Option<&str>, notes: &str) -> Result<i64, DbError> {
        Self::check_status(status)?;
        if notes.trim().is_empty() { return Err(bad("notes are required")); }
        let (g, log, runtime): (i64, String, Option<String>) = self.conn.query_row(
            "SELECT game_id, log_path, runtime FROM test_runs WHERE id = ?1", [run_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .optional()?.ok_or_else(|| bad("no such test run"))?;
        if !Path::new(&log).is_file() { return Err(bad("the run's log file no longer exists")); }
        let dup: bool = self.conn.query_row("SELECT EXISTS(SELECT 1 FROM reports WHERE test_run_id = ?1)", [run_id], |r| r.get(0))?;
        if dup { return Err(bad("this run is already verified")); }
        self.conn.execute("INSERT INTO reports(game_id, source, status, anticheat, runtime, notes, evidence, test_run_id) VALUES (?1,'verified_test',?2,?3,?4,?5,?6,?7)",
            params![g, status, anticheat, runtime, notes, log, run_id])?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn runs(&self, appid: Option<u32>) -> Result<Vec<TestRun>, DbError> {
        let mut st = self.conn.prepare_cached(
            "SELECT t.id, g.steam_appid, t.profile_id, t.runtime, t.started_at, t.finished_at, t.exit_code, t.log_path, t.outcome, t.notes,
                    (SELECT id FROM reports r WHERE r.test_run_id = t.id)
             FROM test_runs t JOIN games g ON g.id = t.game_id WHERE ?1 IS NULL OR g.steam_appid = ?1 ORDER BY t.started_at DESC, t.id DESC")?;
        let rows = st.query_map([appid], |r| Ok(TestRun {
            id: r.get(0)?, steam_appid: r.get(1)?, profile_id: r.get(2)?, runtime: r.get(3)?, started_at: r.get(4)?, finished_at: r.get(5)?,
            exit_code: r.get(6)?, log_path: r.get(7)?, outcome: r.get(8)?, notes: r.get(9)?, verified_report: r.get(10)?,
        }))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn reports(&self, appid: u32) -> Result<Vec<Report>, DbError> {
        let mut st = self.conn.prepare_cached(
            "SELECT r.id, source, status, anticheat, runtime, distro, kernel, gpu, gpu_driver, notes, evidence, test_run_id, r.created_at, origin, signer, original_source
             FROM reports r JOIN games g ON g.id = r.game_id WHERE g.steam_appid = ?1 ORDER BY r.created_at DESC, r.id DESC")?;
        let rows = st.query_map([appid], |r| Ok(Report {
            id: r.get(0)?, source: r.get(1)?, status: r.get(2)?, anticheat: r.get(3)?, runtime: r.get(4)?, distro: r.get(5)?,
            kernel: r.get(6)?, gpu: r.get(7)?, gpu_driver: r.get(8)?, notes: r.get(9)?, evidence: r.get(10)?, test_run_id: r.get(11)?, created_at: r.get(12)?,
            origin: r.get(13)?, signer: r.get(14)?, original_source: r.get(15)?,
        }))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn summary(&self, appid: u32) -> Result<Summary, DbError> {
        let reps = self.reports(appid)?;
        let count = |s: &str| reps.iter().filter(|r| r.source == s && r.origin == "local").count();
        let best = ["verified_test", "developer", "community"].iter().find_map(|s| reps.iter().find(|r| r.source == *s));
        Ok(Summary {
            steam_appid: appid,
            status: best.map(|r| r.status.clone()).unwrap_or_else(|| "unknown".into()),
            source: best.map(|r| r.source.clone()),
            verified: count("verified_test"), developer: count("developer"), community: count("community"),
            imported: reps.iter().filter(|r| r.origin == "imported").count(),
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
    fn upgrades_v1_database() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("v1.sqlite");
        { let c = Connection::open(&p).unwrap(); c.execute_batch(MIGRATIONS[0]).unwrap(); c.pragma_update(None, "user_version", 1).unwrap();
          c.execute("INSERT INTO games(steam_appid,name) VALUES (5,'old')", []).unwrap();
          c.execute("INSERT INTO reports(game_id,source,status,notes) VALUES (1,'community','unknown','kept')", []).unwrap(); }
        let db = Db::open(&p).unwrap();
        assert_eq!(db.schema_version().unwrap(), 2);
        let r = db.reports(5).unwrap();
        assert_eq!((r[0].notes.as_str(), r[0].origin.as_str()), ("kept", "local"));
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
        let db = Db::open_in_memory().unwrap();
        db.add_report(&rep("community", "fully_supported")).unwrap();
        assert_eq!(db.summary(730).unwrap().source.as_deref(), Some("community"));
        assert!(db.add_report(&rep("verified_test", "fully_supported")).is_err());
        assert!(db.add_report(&rep("community", "works")).is_err());
        let mut r = rep("community", "unknown"); r.notes = " ".into(); assert!(db.add_report(&r).is_err());
        // verified test needs an existing log
        let d = tempfile::tempdir().unwrap();
        let mut t = NewTestRun { steam_appid: 730, game_name: "CS2".into(), profile_id: None, runtime: Some("native".into()), started_at: 1, finished_at: Some(2),
            exit_code: Some(0), log_path: d.path().join("missing.log").display().to_string(), outcome: "pass".into(), notes: "menu ok".into(), result_json: None };
        assert!(db.record_run(&t).is_err());
        std::fs::write(d.path().join("t.log"), "log").unwrap();
        t.log_path = d.path().join("t.log").display().to_string();
        let run = db.record_run(&t).unwrap();
        // a run alone is not a claim
        assert_eq!(db.summary(730).unwrap().verified, 0);
        assert!(db.verify_run(run, "bogus", None, "x").is_err());
        assert!(db.verify_run(999, "fully_supported", None, "x").is_err());
        db.verify_run(run, "partially_supported", None, "menu ok").unwrap();
        assert!(db.verify_run(run, "partially_supported", None, "again").is_err());
        assert!(db.runs(Some(730)).unwrap()[0].verified_report.is_some());
        let s = db.summary(730).unwrap();
        assert_eq!((s.status.as_str(), s.source.as_deref(), s.verified, s.community), ("partially_supported", Some("verified_test"), 1, 1));
        // verified reports cannot be deleted through delete_report
        let vid = db.reports(730).unwrap().iter().find(|r| r.source == "verified_test").unwrap().id;
        assert!(!db.delete_report(vid).unwrap());
    }
    #[test]
    fn imported_must_be_signed_community() {
        let db = Db::open_in_memory().unwrap();
        db.conn.execute("INSERT INTO games(steam_appid,name) VALUES (1,'x')", []).unwrap();
        assert!(db.conn.execute("INSERT INTO reports(game_id,source,status,notes,origin,signer) VALUES (1,'developer','unknown','x','imported','ab')", []).is_err());
        assert!(db.conn.execute("INSERT INTO reports(game_id,source,status,notes,origin) VALUES (1,'community','unknown','x','imported')", []).is_err());
        assert!(db.conn.execute("INSERT INTO reports(game_id,source,status,notes,origin,signer,origin_id) VALUES (1,'community','unknown','x','imported','ab',5)", []).is_ok());
    }
    #[test]
    fn sql_constraint_blocks_direct_verified_insert() {
        let db = Db::open_in_memory().unwrap();
        db.conn.execute("INSERT INTO games(steam_appid,name) VALUES (1,'x')", []).unwrap();
        assert!(db.conn.execute("INSERT INTO reports(game_id,source,status,notes) VALUES (1,'verified_test','fully_supported','x')", []).is_err());
    }
}
