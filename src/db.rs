//! SQLite storage (rusqlite, bundled SQLite — no system dependency).
//!
//! Long-term cache schema (2.4): SQL is the local cache — settings,
//! the latest ranking per scope, and up to 180 days of candles
//! (retention configurable), pulled on startup and accumulated
//! forward. It also keeps what the UI needs to start instantly
//! and survive a disconnect:
//!   settings(key PRIMARY KEY, value)
//!       user settings + one overwritten `last_markets_<scope>` JSON row
//!       per scope (latest ranking only, never accumulated history)
//!   candles(coin, interval, ts, open, high, low, close, volume)
//!       PRIMARY KEY (coin, interval, ts) — cache for instant display,
//!       STALE fallback, and points/zoom changes without refetching.
//! The old `market_snapshots` ranking-history table is dropped on open.

use crate::model::{Candle, Market, Scope};
use std::collections::HashMap;
use rusqlite::{params, Connection};
use std::path::PathBuf;

pub struct Db {
    conn: Connection,
    pub path: PathBuf,
}

/// DB file name since the 2.5 rename to Hyperliquid Terminal.
/// Pre-2.5 builds (HLWall) used `hlwall.db`; it is migrated in place
/// (renamed, WAL/SHM sidecars included) so cache + settings survive.
pub const DB_FILE: &str = "hyperliquid-terminal.db";
pub const LEGACY_DB_FILE: &str = "hlwall.db";

/// Resolve the DB path in `dir`, migrating a legacy `hlwall.db`
/// sitting next to it. If the rename fails (e.g. old build still
/// running), fall back to the legacy file so nothing is lost.
fn migrated_db_path(dir: &std::path::Path, legacy_dir: &std::path::Path) -> PathBuf {
    let new = dir.join(DB_FILE);
    if new.exists() {
        return new;
    }
    let old = legacy_dir.join(LEGACY_DB_FILE);
    if old.exists() {
        let _ = std::fs::create_dir_all(dir);
        // Move WAL/SHM sidecars first so the main rename is atomic-ish
        // and no committed-but-uncheckpointed rows are stranded.
        for ext in ["-wal", "-shm"] {
            let src = legacy_dir.join(format!("{LEGACY_DB_FILE}{ext}"));
            let dst = dir.join(format!("{DB_FILE}{ext}"));
            if src.exists() && !dst.exists() {
                let _ = std::fs::rename(&src, &dst);
            }
        }
        if std::fs::rename(&old, &new).is_ok() {
            return new;
        }
        return old; // rename failed: keep using the legacy file
    }
    new
}

/// DB lives next to the exe when writable, else
/// %APPDATA%\HyperliquidTerminal (Windows, legacy %APPDATA%\HLWall
/// migrated) or ~/.local/share/hyperliquid-terminal (Linux).
pub fn default_db_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let probe = dir.join(".hyperliquid-terminal-write-probe");
            if std::fs::write(&probe, b"").is_ok() {
                let _ = std::fs::remove_file(&probe);
                return migrated_db_path(dir, dir);
            }
        }
    }
    #[cfg(windows)]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            let base = PathBuf::from(appdata);
            let dir = base.join("HyperliquidTerminal");
            let _ = std::fs::create_dir_all(&dir);
            return migrated_db_path(&dir, &base.join("HLWall"));
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    let base = PathBuf::from(home).join(".local/share");
    let dir = base.join("hyperliquid-terminal");
    let _ = std::fs::create_dir_all(&dir);
    migrated_db_path(&dir, &base.join("hlwall"))
}

impl Db {
    pub fn open(path: PathBuf) -> Result<Db, String> {
        let conn = Connection::open(&path).map_err(|e| e.to_string())?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA synchronous=NORMAL;
             PRAGMA cache_size=-8000;
             PRAGMA temp_store=MEMORY;
             CREATE TABLE IF NOT EXISTS candles(
                 coin TEXT NOT NULL, interval TEXT NOT NULL, ts INTEGER NOT NULL,
                 open REAL, high REAL, low REAL, close REAL, volume REAL,
                 PRIMARY KEY(coin, interval, ts));
             CREATE INDEX IF NOT EXISTS idx_candles_ts ON candles(ts);
             CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT);
             -- 2.2 slim-down: ranking history is gone. Dropping the old
             -- table (and its index) migrates pre-2.2 databases in place;
             -- candles/settings are untouched.
             DROP INDEX IF EXISTS idx_snap;
             DROP TABLE IF EXISTS market_snapshots;",
        )
        .map_err(|e| e.to_string())?;
        Ok(Db { conn, path })
    }

    pub fn upsert_candles(&mut self, coin: &str, interval: &str, candles: &[Candle]) {
        let tx = match self.conn.transaction() {
            Ok(t) => t,
            Err(_) => return,
        };
        {
            let mut stmt = match tx.prepare(
                "INSERT INTO candles(coin,interval,ts,open,high,low,close,volume)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8)
                 ON CONFLICT(coin,interval,ts) DO UPDATE SET
                   open=?4, high=?5, low=?6, close=?7, volume=?8",
            ) {
                Ok(s) => s,
                Err(_) => return,
            };
            for c in candles {
                let _ = stmt.execute(params![
                    coin, interval, c.ts, c.open, c.high, c.low, c.close, c.volume
                ]);
            }
        }
        let _ = tx.commit();
    }

    pub fn load_candles(&mut self, coin: &str, interval: &str, points: usize) -> Vec<Candle> {
        let mut stmt = match self.conn.prepare_cached(
            "SELECT ts,open,high,low,close,volume FROM candles
             WHERE coin=?1 AND interval=?2 ORDER BY ts DESC LIMIT ?3",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt.query_map(params![coin, interval, points as i64], |r| {
            Ok(Candle {
                ts: r.get(0)?,
                open: r.get(1)?,
                high: r.get(2)?,
                low: r.get(3)?,
                close: r.get(4)?,
                volume: r.get(5)?,
            })
        });
        let mut out: Vec<Candle> = match rows {
            Ok(it) => it.filter_map(|r| r.ok()).collect(),
            Err(_) => Vec::new(),
        };
        out.reverse();
        out
    }

    /// Batch-load the newest `points` candles for many coins in ONE
    /// query (window function over the PK index) instead of one query
    /// per coin on startup / scope / TF switches.
    pub fn load_candles_batch(
        &mut self,
        coins: &[String],
        interval: &str,
        points: usize,
    ) -> HashMap<String, Vec<Candle>> {
        let mut out: HashMap<String, Vec<Candle>> = HashMap::new();
        if coins.is_empty() {
            return out;
        }
        let placeholders = vec!["?"; coins.len()].join(",");
        let sql = format!(
            "SELECT coin,ts,open,high,low,close,volume FROM (
                 SELECT coin,ts,open,high,low,close,volume,
                        ROW_NUMBER() OVER (PARTITION BY coin ORDER BY ts DESC) AS rn
                 FROM candles WHERE interval=? AND coin IN ({placeholders}))
             WHERE rn<=? ORDER BY coin, ts ASC"
        );
        let mut stmt = match self.conn.prepare(&sql) {
            Ok(s) => s,
            Err(_) => return out,
        };
        let mut params: Vec<rusqlite::types::Value> =
            vec![rusqlite::types::Value::Text(interval.to_string())];
        params.extend(
            coins
                .iter()
                .map(|c| rusqlite::types::Value::Text(c.clone())),
        );
        params.push(rusqlite::types::Value::Integer(points as i64));
        let rows = stmt.query_map(rusqlite::params_from_iter(params.iter()), |r| {
            Ok((
                r.get::<_, String>(0)?,
                Candle {
                    ts: r.get(1)?,
                    open: r.get(2)?,
                    high: r.get(3)?,
                    low: r.get(4)?,
                    close: r.get(5)?,
                    volume: r.get(6)?,
                },
            ))
        });
        if let Ok(it) = rows {
            for row in it.flatten() {
                out.entry(row.0).or_default().push(row.1);
            }
        }
        out
    }

    /// (row count, newest ts) for one series — cheap PK-index probe
    /// used to skip backfill / refetch when the cache is already fresh.
    pub fn candle_stats(&self, coin: &str, interval: &str) -> (i64, i64) {
        self.conn
            .query_row(
                "SELECT COUNT(*), COALESCE(MAX(ts),0) FROM candles
                 WHERE coin=?1 AND interval=?2",
                params![coin, interval],
                |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)),
            )
            .unwrap_or((0, 0))
    }

    /// Latest ranking for a scope, stored as ONE overwritten settings row
    /// (instant display on startup — not history, never accumulates).
    pub fn save_last_markets(&self, scope: Scope, markets: &[Market]) {
        if let Ok(json) = serde_json::to_string(markets) {
            self.set_setting(&format!("last_markets_{}", scope.key()), &json);
        }
    }

    pub fn load_last_markets(&self, scope: Scope) -> Vec<Market> {
        self.get_setting(&format!("last_markets_{}", scope.key()))
            .and_then(|json| serde_json::from_str::<Vec<Market>>(&json).ok())
            .unwrap_or_default()
    }

    pub fn get_setting(&self, key: &str) -> Option<String> {
        self.conn
            .query_row("SELECT value FROM settings WHERE key=?1", params![key], |r| {
                r.get::<_, String>(0)
            })
            .ok()
    }

    pub fn set_setting(&self, key: &str, value: &str) {
        let _ = self.conn.execute(
            "INSERT INTO settings(key,value) VALUES(?1,?2)
             ON CONFLICT(key) DO UPDATE SET value=?2",
            params![key, value],
        );
    }

    /// Delete cached candles older than retention days, but always keep
    /// the newest 300 per (coin, interval) so the Single Chart long
    /// window survives even at large TFs (300×1d is 300 days).
    pub fn prune(&self, retention_days: i64, now_ms: i64) {
        if retention_days <= 0 {
            return; // unlimited retention (2.9.19): keep everything
        }
        let cutoff = now_ms - retention_days * 86_400_000;
        // Cheap early exit: nothing older than the cutoff (the common
        // case) skips the full-table window-function scan entirely.
        let oldest: Option<i64> = self
            .conn
            .query_row("SELECT MIN(ts) FROM candles", [], |r| r.get(0))
            .unwrap_or(None);
        if oldest.map(|o| o >= cutoff).unwrap_or(true) {
            return;
        }
        let _ = self.conn.execute(
            "DELETE FROM candles WHERE ts<?1 AND rowid IN (
                 SELECT rowid FROM (
                     SELECT rowid, ROW_NUMBER() OVER (
                         PARTITION BY coin, interval ORDER BY ts DESC) AS rn
                     FROM candles)
                 WHERE rn > 300)",
            params![cutoff],
        );
    }

    pub fn clear_market_data(&self) {
        let _ = self.conn.execute_batch(
            "DELETE FROM candles;
             DELETE FROM settings WHERE key LIKE 'last_markets_%';",
        );
    }

    /// On-disk size of the DB file plus its WAL sidecar, in bytes.
    pub fn file_size(&self) -> u64 {
        let main = std::fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0);
        let wal_path = self.path.with_extension("db-wal");
        let wal = std::fs::metadata(&wal_path).map(|m| m.len()).unwrap_or(0);
        main + wal
    }

    pub fn candle_count(&self) -> i64 {
        self.conn
            .query_row("SELECT COUNT(*) FROM candles", [], |r| r.get(0))
            .unwrap_or(0)
    }

    pub fn table_exists(&self, name: &str) -> bool {
        self.conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                params![name],
                |r| r.get::<_, i64>(0),
            )
            .map(|n| n > 0)
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("hyperliquid-terminal-test-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn roundtrip() {
        let dir = temp_dir("roundtrip");
        let mut db = Db::open(dir.join("t.db")).unwrap();
        let cs = vec![
            Candle { ts: 1000, open: 1.0, high: 2.0, low: 0.5, close: 1.5, volume: 10.0 },
            Candle { ts: 2000, open: 1.5, high: 2.5, low: 1.0, close: 2.0, volume: 20.0 },
        ];
        db.upsert_candles("BTC", "15m", &cs);
        db.upsert_candles("BTC", "15m", &cs); // upsert must not duplicate
        assert_eq!(db.candle_count(), 2);
        let loaded = db.load_candles("BTC", "15m", 60);
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[1].close, 2.0);

        // latest ranking: one overwritten settings row, no history table
        let m = Market {
            coin: "BTC".into(), price: 100.0, prev_day_px: 90.0, day_volume: 1e9,
            funding: 0.0001, open_interest: 5.0, day_high: 0.0, day_low: 0.0,
        };
        db.save_last_markets(Scope::Hl, std::slice::from_ref(&m));
        db.save_last_markets(Scope::Hl, std::slice::from_ref(&m)); // overwrite, not append
        let snap = db.load_last_markets(Scope::Hl);
        assert_eq!(snap.len(), 1);
        assert_eq!(snap[0].coin, "BTC");
        assert!(!db.table_exists("market_snapshots"));

        db.set_setting("lang", "en");
        assert_eq!(db.get_setting("lang").as_deref(), Some("en"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Pre-2.2 database (with market_snapshots) must open fine, keep its
    /// candles/settings, and have the snapshots table dropped.
    #[test]
    fn upgrade_drops_snapshots() {
        let dir = temp_dir("upgrade");
        let path = dir.join("old.db");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE candles(
                     coin TEXT NOT NULL, interval TEXT NOT NULL, ts INTEGER NOT NULL,
                     open REAL, high REAL, low REAL, close REAL, volume REAL,
                     PRIMARY KEY(coin, interval, ts));
                 CREATE TABLE market_snapshots(
                     ts INTEGER NOT NULL, scope TEXT NOT NULL, rank INTEGER NOT NULL,
                     coin TEXT, price REAL, prev_day_px REAL, day_volume REAL,
                     funding REAL, open_interest REAL);
                 CREATE INDEX idx_snap ON market_snapshots(scope, ts);
                 CREATE TABLE settings(key TEXT PRIMARY KEY, value TEXT);
                 INSERT INTO market_snapshots VALUES(1,'hl',1,'BTC',100,90,1e9,0,5);
                 INSERT INTO candles VALUES('BTC','15m',1000,1,2,0.5,1.5,10);
                 INSERT INTO settings VALUES('lang','en');",
            )
            .unwrap();
        }
        let db = Db::open(path).unwrap();
        assert!(!db.table_exists("market_snapshots"), "snapshots table must be dropped");
        assert!(db.table_exists("candles"));
        assert!(db.table_exists("settings"));
        assert_eq!(db.candle_count(), 1);
        assert_eq!(db.get_setting("lang").as_deref(), Some("en"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 2.5 rename: legacy hlwall.db (with WAL sidecar) migrates to
    /// hyperliquid-terminal.db, contents intact; an existing new
    /// file wins and the legacy file is left alone.
    #[test]
    fn legacy_db_migrates_on_rename() {
        let dir = temp_dir("rename");
        let legacy = dir.join(LEGACY_DB_FILE);
        {
            let mut db = Db::open(legacy.clone()).unwrap();
            db.set_setting("lang", "en");
            db.upsert_candles(
                "BTC",
                "15m",
                &[Candle { ts: 1000, open: 1.0, high: 2.0, low: 0.5, close: 1.5, volume: 10.0 }],
            );
        }
        let path = migrated_db_path(&dir, &dir);
        assert_eq!(path, dir.join(DB_FILE));
        assert!(!legacy.exists(), "legacy file renamed away");
        let db = Db::open(path).unwrap();
        assert_eq!(db.get_setting("lang").as_deref(), Some("en"));
        assert_eq!(db.candle_count(), 1);
        drop(db);
        // second call: new file exists, returned as-is
        std::fs::write(&legacy, b"stale").unwrap();
        assert_eq!(migrated_db_path(&dir, &dir), dir.join(DB_FILE));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Prune removes old candles but keeps the newest 300 per series.
    #[test]
    fn prune_keeps_latest_300() {
        let dir = temp_dir("prune");
        let mut db = Db::open(dir.join("t.db")).unwrap();
        let day = 86_400_000i64;
        let cs: Vec<Candle> = (0..350)
            .map(|i| Candle {
                ts: i * day, // all far in the past vs now below
                open: 1.0, high: 1.0, low: 1.0, close: 1.0, volume: 1.0,
            })
            .collect();
        db.upsert_candles("BTC", "1d", &cs);
        db.prune(3, 400 * day);
        assert_eq!(db.candle_count(), 300);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
