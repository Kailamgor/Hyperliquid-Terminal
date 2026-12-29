//! SQLite storage (rusqlite, bundled SQLite — no system dependency).
//!
//! Long-term cache schema (2.4): SQL is the local cache — settings,
//! the latest ranking per scope, and 1m + >=5m candles
//! (retention configurable; 1m is collected off-screen
//! for the combined-rank top 48 since 2.10.47, capped at
//! the newest 24h per coin, 3m stays memory-only). It also keeps what the UI
//! needs to start instantly
//! and survive a disconnect:
//!   settings(key PRIMARY KEY, value)
//!       user settings + one overwritten `last_markets_<scope>` JSON row
//!       per scope (latest ranking only, never accumulated history)
//!   candles(venue, coin, interval, ts, open, high, low, close, volume)
//!       PRIMARY KEY (venue, coin, interval, ts) — cache for instant
//!       display, STALE fallback, and points/zoom changes without
//!       refetching. Venue added in 2.10.42 (Data page already mixes
//!       BN/OKX/Lighter/HYPE): pre-2.10.42 rows migrate to venue
//!       'hl', so a same-named coin on another venue can never
//!       overwrite Hyperliquid candles. Existing callers keep the
//!       venue-less methods, which are exactly venue 'hl'.
//! The old `market_snapshots` ranking-history table is dropped on open.
//!   rank_history(ts, coin, rank)  (2.10.43)
//!       full-market 24h-volume rank snapshots, sampled every
//!       5 minutes and kept 26h, so the Wall corner bubble can
//!       show the true ~24h rank change (the 2.10.40 bubble
//!       compared ~1 minute under a "24h" label and only ever
//!       read flat). ~393 rows per snapshot, pruned on write.

use crate::model::{
    db_stores_candle_tf, tf_millis, Candle, Market, Scope, ONE_MINUTE_KEEP_MS,
};
use std::collections::HashMap;
use rusqlite::{params, Connection};
use std::path::PathBuf;

/// Venue key for Hyperliquid candles; all pre-2.10.42 rows and
/// every venue-less caller use this.
pub const HL_VENUE: &str = "hl";

/// Normalise a venue key: trimmed, lowercase, empty -> 'hl'.
pub fn norm_venue(venue: &str) -> String {
    let v = venue.trim().to_ascii_lowercase();
    if v.is_empty() { HL_VENUE.to_string() } else { v }
}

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
        let mut conn = Connection::open(&path).map_err(|e| e.to_string())?;
        // Restart hardening (2.10.49, "重開會失去回應"):
        // busy_timeout was never set, so it defaulted to
        // 0 -- any write (or the DDL below) that met
        // another connection's write lock failed
        // instantly and silently. On restart that meant
        // Db::open itself could fail under the previous
        // instance's prune/writer lock (App fell back to
        // a temp DB, the writer thread died for the
        // whole session, candle/layout/settings writes
        // were dropped). 2s covers the open/DDL phase;
        // callers then set their own budget (UI 250ms
        // so a frame can never stall long, writer/prune
        // 10s so background writes queue instead of
        // dropping).
        let _ = conn.busy_timeout(std::time::Duration::from_millis(2000));
        // Pragmas best-effort: journal_mode=WAL on an
        // already-WAL DB still wants a brief exclusive
        // lock and can report busy under another writer;
        // that must not fail the open.
        let _ = conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA synchronous=NORMAL;
             PRAGMA cache_size=-8000;
             PRAGMA temp_store=MEMORY;",
        );
        let ddl = conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT);
             -- 2.2 slim-down: ranking history is gone. Dropping the old
             -- table (and its index) migrates pre-2.2 databases in place;
             -- candles/settings are untouched.
             DROP INDEX IF EXISTS idx_snap;
             DROP TABLE IF EXISTS market_snapshots;
             CREATE TABLE IF NOT EXISTS rank_history(
                 ts INTEGER NOT NULL, coin TEXT NOT NULL,
                 rank INTEGER NOT NULL,
                 PRIMARY KEY(ts, coin));
             CREATE INDEX IF NOT EXISTS idx_rank_history_ts
                 ON rank_history(ts);",
        );
        if let Err(e) = ddl {
            // Warm DB under another writer's lock: the
            // schema already exists, so the failed DDL
            // changed nothing and the connection is
            // fully usable (WAL reads never block, writes
            // queue on busy_timeout). Only a genuinely
            // missing schema is fatal.
            let schema_ready = Self::object_exists(&conn, "table", "settings")
                && Self::object_exists(&conn, "table", "candles");
            if !schema_ready {
                return Err(e.to_string());
            }
        }
        Self::migrate_candles_venue(&mut conn)?;
        Ok(Db { conn, path })
    }

    fn object_exists(conn: &Connection, kind: &str, name: &str) -> bool {
        conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type=?1 AND name=?2",
            params![kind, name],
            |r| r.get::<_, i64>(0),
        )
        .map(|n| n > 0)
        .unwrap_or(false)
    }

    /// Per-connection busy budget after open (2.10.49):
    /// UI connection short (a frame must never wait on
    /// a background writer), background connections
    /// long (their writes queue instead of dropping).
    pub fn set_busy_timeout_ms(&self, ms: u64) {
        let _ = self
            .conn
            .busy_timeout(std::time::Duration::from_millis(ms));
    }

    /// Candles venue migration (2.10.42): create the venue-keyed
    /// table on fresh DBs; on a pre-2.10.42 DB rebuild it in one
    /// transaction, tagging every existing row venue 'hl'.
    /// Idempotent: a DB that already has the column is untouched.
    fn migrate_candles_venue(conn: &mut Connection) -> Result<(), String> {
        let has_table: bool = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='candles'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .map(|n| n > 0)
            .unwrap_or(false);
        if !has_table {
            conn.execute_batch(
                "CREATE TABLE candles(
                     venue TEXT NOT NULL DEFAULT 'hl',
                     coin TEXT NOT NULL, interval TEXT NOT NULL, ts INTEGER NOT NULL,
                     open REAL, high REAL, low REAL, close REAL, volume REAL,
                     PRIMARY KEY(venue, coin, interval, ts));
                 CREATE INDEX idx_candles_ts ON candles(ts);",
            )
            .map_err(|e| e.to_string())?;
            return Ok(());
        }
        let has_venue: bool = {
            let mut stmt = conn
                .prepare("PRAGMA table_info(candles)")
                .map_err(|e| e.to_string())?;
            let cols = stmt
                .query_map([], |r| r.get::<_, String>(1))
                .map_err(|e| e.to_string())?;
            cols.flatten().collect::<Vec<_>>().iter().any(|c| c == "venue")
        };
        if has_venue {
            // Same busy tolerance as Db::open (2.10.49):
            // index already present + another writer
            // holding the lock = usable connection.
            if let Err(e) = conn.execute_batch(
                "CREATE INDEX IF NOT EXISTS idx_candles_ts ON candles(ts);",
            ) {
                if !Self::object_exists(conn, "index", "idx_candles_ts") {
                    return Err(e.to_string());
                }
            }
            return Ok(());
        }
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        tx.execute_batch(
            "CREATE TABLE candles_venue_new(
                 venue TEXT NOT NULL DEFAULT 'hl',
                 coin TEXT NOT NULL, interval TEXT NOT NULL, ts INTEGER NOT NULL,
                 open REAL, high REAL, low REAL, close REAL, volume REAL,
                 PRIMARY KEY(venue, coin, interval, ts));
             INSERT INTO candles_venue_new(venue,coin,interval,ts,open,high,low,close,volume)
                 SELECT 'hl',coin,interval,ts,open,high,low,close,volume FROM candles;
             DROP TABLE candles;
             ALTER TABLE candles_venue_new RENAME TO candles;
             CREATE INDEX idx_candles_ts ON candles(ts);",
        )
        .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())
    }

    /// Store candles, writing only rows that are new or actually
    /// changed (2.9.36). The old path upserted every fetched row,
    /// so a 60-bar refresh rewrote ~57 unchanged bars (WAL churn
    /// for nothing). Now the existing rows in the fetched ts
    /// range are read once through the PK index (prepare_cached),
    /// compared exactly — same API decimal parses to the same
    /// f64 bits SQLite stored — and only differences go through
    /// the cached upsert statement. Returns rows written.
    pub fn upsert_candles(&mut self, coin: &str, interval: &str, candles: &[Candle]) -> usize {
        self.upsert_candles_venue(HL_VENUE, coin, interval, candles)
    }

    /// Venue-keyed upsert (2.10.42); see `upsert_candles`.
    pub fn upsert_candles_venue(&mut self, venue: &str, coin: &str, interval: &str, candles: &[Candle]) -> usize {
        // DB floor: 3m never persists, whatever lane
        // fetched it; 1m persists (off-screen collection).
        if !db_stores_candle_tf(interval) {
            return 0;
        }
        let venue = norm_venue(venue);
        if candles.is_empty() {
            return 0;
        }
        let min_ts = candles.iter().map(|c| c.ts).min().unwrap_or(0);
        let max_ts = candles.iter().map(|c| c.ts).max().unwrap_or(0);
        let tx = match self.conn.transaction() {
            Ok(t) => t,
            Err(_) => return 0,
        };
        let mut existing: HashMap<i64, Candle> = HashMap::new();
        {
            let mut stmt = match tx.prepare_cached(
                "SELECT ts,open,high,low,close,volume FROM candles
                 WHERE venue=?1 AND coin=?2 AND interval=?3 AND ts>=?4 AND ts<=?5",
            ) {
                Ok(s) => s,
                Err(_) => return 0,
            };
            let rows = stmt.query_map(params![venue, coin, interval, min_ts, max_ts], |r| {
                Ok(Candle {
                    ts: r.get(0)?,
                    open: r.get(1)?,
                    high: r.get(2)?,
                    low: r.get(3)?,
                    close: r.get(4)?,
                    volume: r.get(5)?,
                })
            });
            if let Ok(it) = rows {
                for c in it.flatten() {
                    existing.insert(c.ts, c);
                }
            }
        }
        let changed: Vec<&Candle> = candles
            .iter()
            .filter(|c| match existing.get(&c.ts) {
                Some(old) => {
                    old.open != c.open
                        || old.high != c.high
                        || old.low != c.low
                        || old.close != c.close
                        || old.volume != c.volume
                }
                None => true,
            })
            .collect();
        let written = changed.len();
        if written > 0 {
            let mut stmt = match tx.prepare_cached(
                "INSERT INTO candles(venue,coin,interval,ts,open,high,low,close,volume)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)
                 ON CONFLICT(venue,coin,interval,ts) DO UPDATE SET
                   open=?5, high=?6, low=?7, close=?8, volume=?9",
            ) {
                Ok(s) => s,
                Err(_) => return 0,
            };
            for c in changed {
                let _ = stmt.execute(params![
                    venue, coin, interval, c.ts, c.open, c.high, c.low, c.close, c.volume
                ]);
            }
        }
        let _ = tx.commit();
        written
    }

    pub fn load_candles(&mut self, coin: &str, interval: &str, points: usize) -> Vec<Candle> {
        self.load_candles_venue(HL_VENUE, coin, interval, points)
    }

    /// Venue-keyed load (2.10.42); see `load_candles`.
    pub fn load_candles_venue(&mut self, venue: &str, coin: &str, interval: &str, points: usize) -> Vec<Candle> {
        // Memory-only TFs never read old DB rows back.
        if !db_stores_candle_tf(interval) {
            return Vec::new();
        }
        let venue = norm_venue(venue);
        let mut stmt = match self.conn.prepare_cached(
            "SELECT ts,open,high,low,close,volume FROM candles
             WHERE venue=?1 AND coin=?2 AND interval=?3 ORDER BY ts DESC LIMIT ?4",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt.query_map(params![venue, coin, interval, points as i64], |r| {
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

    /// Batch-load the newest `points` candles for many coins
    /// (2.9.36): one indexed `ORDER BY ts DESC LIMIT` probe per
    /// coin through the prepare_cached statement. The old
    /// ROW_NUMBER() window query scanned every stored row of
    /// those series (24 coins x up to 5,000 bars) to return
    /// 24 x points; per-coin LIMIT walks the PK index straight
    /// to the newest bars and stops.
    pub fn load_candles_batch(
        &mut self,
        coins: &[String],
        interval: &str,
        points: usize,
    ) -> HashMap<String, Vec<Candle>> {
        self.load_candles_batch_venue(HL_VENUE, coins, interval, points)
    }

    /// Venue-keyed batch load (2.10.42).
    pub fn load_candles_batch_venue(
        &mut self,
        venue: &str,
        coins: &[String],
        interval: &str,
        points: usize,
    ) -> HashMap<String, Vec<Candle>> {
        let mut out: HashMap<String, Vec<Candle>> = HashMap::new();
        for coin in coins {
            let cs = self.load_candles_venue(venue, coin, interval, points);
            if !cs.is_empty() {
                out.insert(coin.clone(), cs);
            }
        }
        out
    }

    /// Newest stored ts for one series (0 when empty) — a pure
    /// MAX(ts) PK-index probe, no COUNT(*) scan (2.9.36).
    pub fn candle_latest_ts(&self, coin: &str, interval: &str) -> i64 {
        self.candle_latest_ts_venue(HL_VENUE, coin, interval)
    }

    /// Venue-keyed latest-ts probe (2.10.42).
    pub fn candle_latest_ts_venue(&self, venue: &str, coin: &str, interval: &str) -> i64 {
        if !db_stores_candle_tf(interval) {
            return 0;
        }
        let venue = norm_venue(venue);
        self.conn
            .query_row(
                "SELECT COALESCE(MAX(ts),0) FROM candles
                 WHERE venue=?1 AND coin=?2 AND interval=?3",
                params![venue, coin, interval],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0)
    }

    /// Does the cache hold at least `want` bars for this series,
    /// and what is the newest ts? (2.9.36) Two index probes:
    /// MAX(ts) for freshness and the ts at OFFSET want-1 for
    /// coverage — replacing COUNT(*) over the whole series,
    /// which the prefetch scan ran thousands of times on the
    /// UI thread.
    pub fn candle_coverage(&self, coin: &str, interval: &str, want: usize) -> (bool, i64) {
        self.candle_coverage_venue(HL_VENUE, coin, interval, want)
    }

    /// Venue-keyed coverage probe (2.10.42).
    pub fn candle_coverage_venue(&self, venue: &str, coin: &str, interval: &str, want: usize) -> (bool, i64) {
        let venue = norm_venue(venue);
        let latest = self.candle_latest_ts_venue(&venue, coin, interval);
        if latest == 0 || want == 0 {
            return (want == 0 && latest > 0, latest);
        }
        let nth: Option<i64> = self
            .conn
            .query_row(
                "SELECT ts FROM candles WHERE venue=?1 AND coin=?2 AND interval=?3
                 ORDER BY ts DESC LIMIT 1 OFFSET ?4",
                params![venue, coin, interval, (want - 1) as i64],
                |r| r.get::<_, i64>(0),
            )
            .ok();
        // Contiguity (2.10.1): count alone hid holes — a series
        // with 54/60 bars and a missing middle counted as
        // covered, so only the newest gap was fetched and the
        // hole never filled. The want-th newest bar must sit
        // within (want-1) steps + 2 bars tolerance of latest;
        // wider span = holes inside the window = not covered,
        // caller fetches the full window and fills them. Holes
        // older than the window stay (prune/retention owns
        // them; display never reaches there).
        let step = tf_millis(interval).max(1);
        let covered = nth
            .map(|nth_ts| latest - nth_ts <= (want as i64 - 1) * step + 2 * step)
            .unwrap_or(false);
        (covered, latest)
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

    /// Persist one full-market rank snapshot (2.10.43) and
    /// prune anything older than `keep_ms` before it, in one
    /// transaction. Re-saving the same ts replaces its rows.
    pub fn save_rank_snapshot(
        &mut self,
        ts: i64,
        ranks: &[(String, usize)],
        keep_ms: i64,
    ) {
        if ranks.is_empty() {
            return;
        }
        let tx = match self.conn.transaction() {
            Ok(t) => t,
            Err(_) => return,
        };
        let _ = tx.execute("DELETE FROM rank_history WHERE ts=?1", params![ts]);
        {
            let mut stmt = match tx.prepare_cached(
                "INSERT INTO rank_history(ts,coin,rank) VALUES(?1,?2,?3)",
            ) {
                Ok(s) => s,
                Err(_) => return,
            };
            for (coin, rank) in ranks {
                let _ = stmt.execute(params![ts, coin, *rank as i64]);
            }
        }
        let _ = tx.execute(
            "DELETE FROM rank_history WHERE ts<?1",
            params![ts - keep_ms],
        );
        let _ = tx.commit();
    }

    /// Load rank snapshots at/after `since_ms`, ascending:
    /// (ts, coin -> rank). Corrupt rows are skipped, never
    /// fatal -- a damaged history just means no baseline yet.
    pub fn load_rank_history(
        &self,
        since_ms: i64,
    ) -> Vec<(i64, HashMap<String, usize>)> {
        let mut out: Vec<(i64, HashMap<String, usize>)> = Vec::new();
        let mut stmt = match self.conn.prepare(
            "SELECT ts,coin,rank FROM rank_history
             WHERE ts>=?1 ORDER BY ts",
        ) {
            Ok(s) => s,
            Err(_) => return out,
        };
        let rows = stmt.query_map(params![since_ms], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        });
        if let Ok(rows) = rows {
            for (ts, coin, rank) in rows.flatten() {
                if rank <= 0 || coin.is_empty() {
                    continue;
                }
                match out.last_mut() {
                    Some((last_ts, map)) if *last_ts == ts => {
                        map.insert(coin, rank as usize);
                    }
                    _ => {
                        let mut map = HashMap::new();
                        map.insert(coin, rank as usize);
                        out.push((ts, map));
                    }
                }
            }
        }
        out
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
    /// the newest 300 per (venue, coin, interval) so the Single Chart long
    /// window survives even at large TFs (300×1d is 300 days).
    /// Returns rows deleted.
    pub fn prune(&self, retention_days: i64, now_ms: i64) -> usize {
        // 3m is memory-only: drop any legacy rows even
        // under unlimited retention. Stored 1m (top-48
        // off-screen collection since 2.10.47, plus any
        // triggered #49+ fetches) is capped at the
        // newest 24h per coin -- latest 300 always kept so
        // a long-closed app still paints instantly -- or
        // 1,440 bars/day/coin would grow the DB without
        // bound. Runs off the startup path (own
        // thread/connection in App::new).
        //
        // Restart hardening (2.10.49): the old prune ran
        // ROW_NUMBER() window scans over every 1m row --
        // and, once the DB matured past retention, over
        // the WHOLE candles table -- inside single DELETE
        // statements at every startup. Measured on a
        // 1.71M-row / 194MB warm DB: 0.26s (1m scan) and
        // 1.84s (full scan) just to count, with the write
        // lock held for the scan plus the delete of up to
        // ~1.5M rows in one transaction. With
        // busy_timeout=0 every other connection's writes
        // failed silently for that whole window (writer
        // upserts, layout/settings/markets saves), and a
        // reopen inside the window could fail Db::open
        // outright. Now: per-series index probes find the
        // keep-from ts (300th newest) and the oldest ts,
        // deletes are PK range deletes in 5,000-row
        // chunks with the lock released (and a short
        // sleep) between chunks, so foreground writes
        // interleave instead of dropping. Semantics are
        // unchanged: delete ts < cutoff beyond the newest
        // 300 per series; 1m cutoff is 24h, other TFs use
        // retention (<=0 = unlimited, 2.9.19).
        let mut deleted = 0usize;
        // Legacy 3m rows, chunked like everything else.
        loop {
            let n = self
                .conn
                .execute(
                    "DELETE FROM candles WHERE rowid IN (
                         SELECT rowid FROM candles WHERE interval='3m' LIMIT 5000)",
                    [],
                )
                .unwrap_or(0);
            deleted += n;
            if n < 5000 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let cutoff_1m = now_ms - ONE_MINUTE_KEEP_MS;
        let cutoff_ret = if retention_days > 0 {
            now_ms - retention_days * 86_400_000
        } else {
            i64::MIN // unlimited: retention deletes nothing
        };
        // Series list via the PK prefix (skip-scan, no
        // table scan), then two index probes per series.
        let series: Vec<(String, String, String)> = {
            let mut out = Vec::new();
            if let Ok(mut stmt) = self.conn.prepare(
                "SELECT venue, coin, interval FROM candles GROUP BY venue, coin, interval",
            ) {
                if let Ok(rows) = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                }) {
                    out.extend(rows.flatten());
                }
            }
            out
        };
        for (venue, coin, interval) in series {
            if interval == "3m" {
                continue; // handled above
            }
            let cutoff = if interval == "1m" {
                cutoff_1m.max(cutoff_ret)
            } else {
                cutoff_ret
            };
            if cutoff == i64::MIN {
                continue;
            }
            // Oldest stored ts: nothing older than the
            // cutoff = nothing to do for this series.
            let oldest: Option<i64> = self
                .conn
                .query_row(
                    "SELECT MIN(ts) FROM candles
                     WHERE venue=?1 AND coin=?2 AND interval=?3",
                    params![venue, coin, interval],
                    |r| r.get(0),
                )
                .unwrap_or(None);
            if oldest.map(|o| o >= cutoff).unwrap_or(true) {
                continue;
            }
            // Keep-from = ts of the 300th newest bar;
            // rows strictly older are beyond the newest
            // 300. Series with <=300 rows keep everything.
            let keep_from: Option<i64> = self
                .conn
                .query_row(
                    "SELECT ts FROM candles
                     WHERE venue=?1 AND coin=?2 AND interval=?3
                     ORDER BY ts DESC LIMIT 1 OFFSET 299",
                    params![venue, coin, interval],
                    |r| r.get(0),
                )
                .ok();
            let Some(keep_from) = keep_from else { continue };
            let bound = cutoff.min(keep_from);
            loop {
                let n = self
                    .conn
                    .execute(
                        "DELETE FROM candles WHERE rowid IN (
                             SELECT rowid FROM candles
                             WHERE venue=?1 AND coin=?2 AND interval=?3 AND ts<?4
                             LIMIT 5000)",
                        params![venue, coin, interval, bound],
                    )
                    .unwrap_or(0);
                deleted += n;
                if n < 5000 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
        deleted
    }

    pub fn clear_market_data(&self) {
        let _ = self.conn.execute_batch(
            "DELETE FROM candles;
             DELETE FROM rank_history;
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
        assert_eq!(db.upsert_candles("BTC", "15m", &cs), 2);
        // Identical re-fetch writes nothing (2.9.36 changed-only).
        assert_eq!(db.upsert_candles("BTC", "15m", &cs), 0);
        assert_eq!(db.candle_count(), 2);
        // Forming-bar update writes exactly the changed row.
        let mut updated = cs.clone();
        updated[1].close = 2.25;
        assert_eq!(db.upsert_candles("BTC", "15m", &updated), 1);
        assert_eq!(db.load_candles("BTC", "15m", 60)[1].close, 2.25);
        // Coverage / latest probes (MAX + OFFSET, no COUNT).
        assert_eq!(db.candle_latest_ts("BTC", "15m"), 2000);
        assert_eq!(db.candle_coverage("BTC", "15m", 2), (true, 2000));
        assert_eq!(db.candle_coverage("BTC", "15m", 3), (false, 2000));
        assert_eq!(db.candle_coverage("ETH", "15m", 1), (false, 0));
        // Batch load is per-coin newest-LIMIT.
        db.upsert_candles("ETH", "15m", &cs);
        let batch = db.load_candles_batch(
            &["BTC".to_string(), "ETH".to_string(), "SOL".to_string()],
            "15m",
            1,
        );
        assert_eq!(batch.len(), 2);
        assert_eq!(batch["BTC"][0].ts, 2000);
        assert_eq!(batch["ETH"][0].ts, 2000);
        let loaded = db.load_candles("BTC", "15m", 60);
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[1].close, 2.25);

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
    /// 2.10.46: 1m persists and loads (off-screen
    /// collection), 3m never does, prune drops legacy 3m
    /// even unlimited and caps stored 1m at newest 24h
    /// (latest 300 always kept).
    #[test]
    fn one_minute_persists_3m_never_and_1m_prune_cap() {
        let dir = temp_dir("1mcollect");
        let mut db = Db::open(dir.join("t.db")).unwrap();
        let cs = vec![Candle {
            ts: 1000, open: 1.0, high: 2.0, low: 0.5, close: 1.5, volume: 10.0,
        }];
        assert_eq!(db.upsert_candles("BTC", "1m", &cs), 1);
        assert_eq!(db.upsert_candles("BTC", "3m", &cs), 0);
        assert_eq!(db.upsert_candles("BTC", "5m", &cs), 1);
        assert_eq!(db.load_candles("BTC", "1m", 60).len(), 1);
        assert!(db.load_candles("BTC", "3m", 60).is_empty());
        assert_eq!(db.candle_latest_ts("BTC", "1m"), 1000);
        assert_eq!(db.candle_coverage("BTC", "1m", 1), (true, 1000));
        // Legacy 3m row: prune unlimited drops only it.
        db.conn
            .execute(
                "INSERT INTO candles(venue,coin,interval,ts,open,high,low,close,volume)
                 VALUES('hl','BTC','3m',2000,1,2,0.5,1.5,10)",
                [],
            )
            .unwrap();
        db.prune(0, 10_000);
        assert_eq!(db.candle_count(), 2);
        // 1m cap: 400 bars spanning >24h, prune keeps the
        // newest 24h window but never fewer than 300.
        let day = 86_400_000i64;
        let many: Vec<Candle> = (0..400)
            .map(|i| Candle {
                ts: day + i * 60_000,
                open: 1.0, high: 1.0, low: 1.0, close: 1.0, volume: 1.0,
            })
            .collect();
        db.upsert_candles("ETH", "1m", &many);
        // now = last bar + 12h: cutoff keeps bars newer
        // than last-12h (720m window = 720 bars > 400), so
        // nothing in the 400 is dropped yet.
        let last = day + 399 * 60_000;
        db.prune(0, last + 12 * 3_600_000);
        assert_eq!(db.load_candles("ETH", "1m", 500).len(), 400);
        // now = last + 48h: all 400 are older than 24h,
        // latest 300 survive.
        db.prune(0, last + 48 * 3_600_000);
        assert_eq!(db.load_candles("ETH", "1m", 500).len(), 300);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 2.10.42 venue migration: a pre-venue DB keeps every row,
    /// tagged 'hl'; reopening is idempotent; the same coin on
    /// another venue never overwrites HL candles.
    #[test]
    fn venue_migration_tags_hl_and_isolates_venues() {
        let dir = temp_dir("venue");
        let path = dir.join("old.db");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE candles(
                     coin TEXT NOT NULL, interval TEXT NOT NULL, ts INTEGER NOT NULL,
                     open REAL, high REAL, low REAL, close REAL, volume REAL,
                     PRIMARY KEY(coin, interval, ts));
                 INSERT INTO candles VALUES('BTC','15m',1000,1,2,0.5,1.5,10);
                 INSERT INTO candles VALUES('BTC','15m',2000,1.5,2.5,1,2,20);",
            )
            .unwrap();
        }
        let mut db = Db::open(path.clone()).unwrap();
        assert_eq!(db.candle_count(), 2);
        assert_eq!(db.load_candles("BTC", "15m", 60)[1].close, 2.0);
        assert_eq!(db.load_candles_venue("hl", "BTC", "15m", 60).len(), 2);
        assert_eq!(db.load_candles_venue("bn", "BTC", "15m", 60).len(), 0);
        // Same coin/interval/ts on BN: separate row, HL untouched.
        let bn = [Candle { ts: 2000, open: 9.0, high: 9.0, low: 9.0, close: 9.5, volume: 1.0 }];
        assert_eq!(db.upsert_candles_venue("BN", "BTC", "15m", &bn), 1);
        assert_eq!(db.candle_count(), 3);
        assert_eq!(db.load_candles("BTC", "15m", 60)[1].close, 2.0);
        assert_eq!(db.load_candles_venue("bn", "BTC", "15m", 60)[0].close, 9.5);
        assert_eq!(db.candle_latest_ts_venue("bn", "BTC", "15m"), 2000);
        assert_eq!(db.candle_coverage_venue("bn", "BTC", "15m", 1), (true, 2000));
        drop(db);
        // Reopen: migration idempotent, rows intact.
        let db = Db::open(path).unwrap();
        assert_eq!(db.candle_count(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 2.10.43 rank history: snapshots roundtrip grouped by
    /// ts, same-ts re-save replaces, old snapshots prune on
    /// write, clear_market_data wipes the history too.
    #[test]
    fn rank_history_roundtrip_prune_and_clear() {
        let dir = temp_dir("rankhist");
        let mut db = Db::open(dir.join("t.db")).unwrap();
        let hour = 3_600_000i64;
        let snap = |btc: usize, eth: usize| {
            vec![("BTC".to_string(), btc), ("ETH".to_string(), eth)]
        };
        db.save_rank_snapshot(0, &snap(1, 2), 26 * hour);
        db.save_rank_snapshot(24 * hour, &snap(2, 1), 26 * hour);
        let hist = db.load_rank_history(0);
        assert_eq!(hist.len(), 2);
        assert_eq!(hist[0].0, 0);
        assert_eq!(hist[0].1["BTC"], 1);
        assert_eq!(hist[1].1["BTC"], 2);
        // Same ts replaces, never duplicates.
        db.save_rank_snapshot(24 * hour, &snap(3, 1), 26 * hour);
        let hist = db.load_rank_history(0);
        assert_eq!(hist.len(), 2);
        assert_eq!(hist[1].1["BTC"], 3);
        // Writing past the keep window prunes the old snapshot.
        db.save_rank_snapshot(30 * hour, &snap(1, 2), 26 * hour);
        let hist = db.load_rank_history(0);
        assert_eq!(hist.len(), 2);
        assert_eq!(hist[0].0, 24 * hour);
        // Since-filter and clear.
        assert_eq!(db.load_rank_history(25 * hour).len(), 1);
        db.clear_market_data();
        assert!(db.load_rank_history(0).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 2.10.49 restart hardening: opening a warm DB
    /// while another connection holds the write lock
    /// (previous instance's prune/writer still active
    /// during a reopen) must succeed and read fine --
    /// before this, the DDL batch failed with
    /// "database is locked" (busy_timeout defaulted to
    /// 0), App fell back to a temp DB and the writer
    /// thread died for the session.
    #[test]
    fn open_under_write_lock_succeeds_on_warm_db() {
        let dir = temp_dir("lockopen");
        let path = dir.join("t.db");
        {
            let mut db = Db::open(path.clone()).unwrap();
            db.set_setting("lang", "en");
            db.upsert_candles(
                "BTC",
                "15m",
                &[Candle { ts: 1000, open: 1.0, high: 2.0, low: 0.5, close: 1.5, volume: 10.0 }],
            );
        }
        // Holder connection: open write transaction.
        let holder = Connection::open(&path).unwrap();
        holder.execute_batch("BEGIN IMMEDIATE; INSERT INTO settings VALUES('x','1')").unwrap();
        let db = Db::open(path.clone()).expect("warm open under write lock");
        assert_eq!(db.get_setting("lang").as_deref(), Some("en"));
        assert_eq!(db.candle_count(), 1);
        drop(db);
        holder.execute_batch("ROLLBACK").unwrap();
        drop(holder);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 2.10.49 chunked prune: same semantics as the old
    /// window-scan prune (newest 300 per series always
    /// kept, 1m capped at 24h, 3m dropped, unlimited
    /// retention keeps other TFs) across chunk
    /// boundaries (>5,000 deletable rows in one series).
    #[test]
    fn prune_chunked_keeps_newest_300_across_chunks() {
        let dir = temp_dir("prunechunk");
        let mut db = Db::open(dir.join("t.db")).unwrap();
        let day = 86_400_000i64;
        let now = 400 * day;
        // 6,000 old 15m bars: retention 180d deletes all
        // but the newest 300, in two chunks.
        let many: Vec<Candle> = (0..6000)
            .map(|i| Candle {
                ts: i * 900_000,
                open: 1.0, high: 1.0, low: 1.0, close: 1.0, volume: 1.0,
            })
            .collect();
        db.upsert_candles("BTC", "15m", &many);
        // Fresh 15m series inside retention: untouched.
        let fresh: Vec<Candle> = (0..400)
            .map(|i| Candle {
                ts: now - (400 - i) * 900_000,
                open: 1.0, high: 1.0, low: 1.0, close: 1.0, volume: 1.0,
            })
            .collect();
        db.upsert_candles("ETH", "15m", &fresh);
        let deleted = db.prune(180, now);
        assert_eq!(deleted, 5700);
        assert_eq!(db.load_candles("BTC", "15m", 7000).len(), 300);
        assert_eq!(db.load_candles("ETH", "15m", 7000).len(), 400);
        // Unlimited retention: old 15m rows stay.
        let deleted = db.prune(0, now + 400 * day);
        assert_eq!(deleted, 0);
        assert_eq!(db.load_candles("BTC", "15m", 7000).len(), 300);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
