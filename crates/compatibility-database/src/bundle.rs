//! Signed report bundles for sharing community compatibility data.
//!
//! * Export: this machine's LOCAL reports (community + verified), signed with a
//!   per-user ed25519 key kept in KProton's data dir (0600).
//! * Import: signature is checked, then every report is stored as an IMPORTED
//!   COMMUNITY report, whatever it was at the source (the original label is kept
//!   in `original_source` for display). A signature proves which key produced
//!   the bundle and that it was not modified, NOT that the data is true.
use crate::{Db, DbError};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const FORMAT: &str = "kproton-reports";
pub const VERSION: u32 = 1;
const MAX_REPORTS: usize = 10_000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct BundleReport {
    pub id: i64,
    pub steam_appid: u32,
    pub game_name: String,
    pub source: String,
    pub status: String,
    pub anticheat: Option<String>,
    pub runtime: Option<String>,
    pub distro: Option<String>,
    pub kernel: Option<String>,
    pub gpu: Option<String>,
    pub gpu_driver: Option<String>,
    pub notes: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Payload { pub format: String, pub version: u32, pub signer: String, pub created_at: i64, pub reports: Vec<BundleReport> }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bundle { #[serde(flatten)] pub payload: Payload, pub signature: String }

fn bad(m: impl Into<String>) -> DbError { DbError::Invalid(m.into()) }

/// Load or create the signing key (32 random bytes, file mode 0600).
pub fn load_or_create_key(path: &Path) -> Result<SigningKey, DbError> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    if let Ok(b) = std::fs::read(path) {
        let mode = std::fs::metadata(path).map(|m| m.permissions().mode() & 0o077).unwrap_or(0);
        if mode != 0 { return Err(bad(format!("{} must not be readable by others (chmod 600)", path.display()))); }
        let arr: [u8; 32] = b.try_into().map_err(|_| bad("corrupt signing key"))?;
        return Ok(SigningKey::from_bytes(&arr));
    }
    let mut seed = [0u8; 32];
    getrandom::fill(&mut seed).map_err(|e| bad(e.to_string()))?;
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| bad(e.to_string()))?;
        std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700)).map_err(|e| bad(e.to_string()))?;
    }
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path).map_err(|e| bad(e.to_string()))?;
    f.write_all(&seed).map_err(|e| bad(e.to_string()))?;
    Ok(SigningKey::from_bytes(&seed))
}

pub fn fingerprint(key_hex: &str) -> String { key_hex.chars().take(16).collect() }

impl Db {
    pub fn export_bundle(&self, key: &SigningKey, now: i64) -> Result<Bundle, DbError> {
        let mut st = self.conn.prepare(
            "SELECT r.id, g.steam_appid, g.name, source, status, anticheat, runtime, distro, kernel, gpu, gpu_driver, notes, r.created_at
             FROM reports r JOIN games g ON g.id = r.game_id
             WHERE r.origin = 'local' AND r.source IN ('community','verified_test') ORDER BY r.id")?;
        let reports = st.query_map([], |r| Ok(BundleReport {
            id: r.get(0)?, steam_appid: r.get(1)?, game_name: r.get(2)?, source: r.get(3)?, status: r.get(4)?, anticheat: r.get(5)?,
            runtime: r.get(6)?, distro: r.get(7)?, kernel: r.get(8)?, gpu: r.get(9)?, gpu_driver: r.get(10)?, notes: r.get(11)?, created_at: r.get(12)?,
        }))?.collect::<Result<Vec<_>, _>>()?;
        let payload = Payload { format: FORMAT.into(), version: VERSION, signer: hex::encode(key.verifying_key().to_bytes()), created_at: now, reports };
        let msg = serde_json::to_vec(&payload).map_err(|e| bad(e.to_string()))?;
        Ok(Bundle { signature: hex::encode(key.sign(&msg).to_bytes()), payload })
    }

    /// Verify and import. Returns (inserted, skipped_duplicates). Refuses bundles
    /// signed by this machine's own key (they are already local).
    pub fn import_bundle(&mut self, b: &Bundle, own_key: Option<&VerifyingKey>) -> Result<(usize, usize), DbError> {
        let p = &b.payload;
        if p.format != FORMAT || p.version != VERSION { return Err(bad("unsupported bundle format/version")); }
        if p.reports.len() > MAX_REPORTS { return Err(bad("bundle too large")); }
        let kb: [u8; 32] = hex::decode(&p.signer).ok().and_then(|v| v.try_into().ok()).ok_or_else(|| bad("bad signer key"))?;
        let vk = VerifyingKey::from_bytes(&kb).map_err(|_| bad("bad signer key"))?;
        if own_key.is_some_and(|k| *k == vk) { return Err(bad("this bundle was exported from this machine")); }
        let sb: [u8; 64] = hex::decode(&b.signature).ok().and_then(|v| v.try_into().ok()).ok_or_else(|| bad("bad signature encoding"))?;
        let msg = serde_json::to_vec(p).map_err(|e| bad(e.to_string()))?;
        vk.verify(&msg, &Signature::from_bytes(&sb)).map_err(|_| bad("signature verification FAILED; bundle was modified or forged"))?;

        let tx = self.conn.transaction()?;
        let (mut ins, mut dup) = (0, 0);
        for r in &p.reports {
            if !crate::STATUSES.contains(&r.status.as_str()) || r.notes.trim().is_empty() || r.notes.len() > 4096
                || r.game_name.trim().is_empty() || r.game_name.len() > 256 { return Err(bad(format!("invalid report {}", r.id))); }
            tx.execute("INSERT INTO games(steam_appid, name) VALUES (?1, ?2) ON CONFLICT(steam_appid) DO NOTHING", params![r.steam_appid, r.game_name])?;
            let g: i64 = tx.query_row("SELECT id FROM games WHERE steam_appid = ?1", [r.steam_appid], |x| x.get(0))?;
            let n = tx.execute(
                "INSERT OR IGNORE INTO reports(game_id, source, status, anticheat, runtime, distro, kernel, gpu, gpu_driver, notes, created_at, origin, signer, origin_id, original_source)
                 VALUES (?1,'community',?2,?3,?4,?5,?6,?7,?8,?9,?10,'imported',?11,?12,?13)",
                params![g, r.status, r.anticheat, r.runtime, r.distro, r.kernel, r.gpu, r.gpu_driver, r.notes, r.created_at, p.signer, r.id, r.source])?;
            if n == 1 { ins += 1 } else { dup += 1 }
        }
        tx.commit()?;
        Ok((ins, dup))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NewReport;

    fn db_with_report(name: &str) -> Db {
        let db = Db::open_in_memory().unwrap();
        db.add_report(&NewReport { steam_appid: 730, game_name: name.into(), source: "community".into(), status: "partially_supported".into(),
            anticheat: None, runtime: None, distro: Some("Nobara 44".into()), kernel: None, gpu: None, gpu_driver: None, notes: "menus ok".into(), evidence: None }).unwrap();
        db
    }

    #[test]
    fn export_import_roundtrip_and_tamper() {
        let d = tempfile::tempdir().unwrap();
        let ka = load_or_create_key(&d.path().join("a/key")).unwrap();
        let kb = load_or_create_key(&d.path().join("b/key")).unwrap();
        // key is persisted and reused
        assert_eq!(load_or_create_key(&d.path().join("a/key")).unwrap().to_bytes(), ka.to_bytes());

        let a = db_with_report("CS2");
        let bundle = a.export_bundle(&ka, 100).unwrap();
        let json = serde_json::to_string(&bundle).unwrap();

        let mut b = Db::open_in_memory().unwrap();
        // own bundle refused
        assert!(b.import_bundle(&bundle, Some(&ka.verifying_key())).is_err());
        let parsed: Bundle = serde_json::from_str(&json).unwrap();
        assert_eq!(b.import_bundle(&parsed, Some(&kb.verifying_key())).unwrap(), (1, 0));
        assert_eq!(b.import_bundle(&parsed, Some(&kb.verifying_key())).unwrap(), (0, 1)); // dedup
        let r = &b.reports(730).unwrap()[0];
        assert_eq!((r.origin.as_str(), r.source.as_str(), r.original_source.as_deref()), ("imported", "community", Some("community")));
        assert_eq!(b.summary(730).unwrap().imported, 1);

        // tampering breaks the signature
        let mut t: Bundle = serde_json::from_str(&json).unwrap();
        t.payload.reports[0].status = "fully_supported".into();
        assert!(Db::open_in_memory().unwrap().import_bundle(&t, None).unwrap_err().to_string().contains("FAILED"));
        // relabeling as verified is impossible: imported rows are always community
        let mut v: Bundle = serde_json::from_str(&json).unwrap();
        v.payload.reports[0].source = "verified_test".into();
        assert!(Db::open_in_memory().unwrap().import_bundle(&v, None).is_err());
    }

    #[test]
    fn key_permissions_enforced() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("k");
        load_or_create_key(&p).unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(load_or_create_key(&p).is_err());
    }
}
