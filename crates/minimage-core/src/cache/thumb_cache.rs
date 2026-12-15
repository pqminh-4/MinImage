use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

use parking_lot::Mutex;
use rusqlite::{params, Connection};

use crate::decoder::{blake_like_hash, decode_file_fast, resize_rgba_simd};

const MAX_THUMB_ROWS: i64 = 4_000;

/// Persistent SQLite WebP thumbnail cache with LRU pruning so large folders scroll at 120fps
/// without unbounded disk growth.
pub struct ThumbCache {
    conn: Mutex<Connection>,
    writes_since_prune: AtomicU64,
}

impl ThumbCache {
    pub fn open(db_path: &Path) -> Result<Self, String> {
        if let Some(parent) = db_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(db_path)
            .map_err(|e| format!("Failed opening thumbnail SQLite cache: {e}"))?;
        let _ = conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             CREATE TABLE IF NOT EXISTS thumbnails (
                 cache_key TEXT PRIMARY KEY,
                 width INTEGER NOT NULL,
                 height INTEGER NOT NULL,
                 webp BLOB NOT NULL,
                 updated_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_thumbnails_updated ON thumbnails(updated_at);",
        );
        Ok(Self {
            conn: Mutex::new(conn),
            writes_since_prune: AtomicU64::new(0),
        })
    }

    pub fn cache_key_for_file(path: &Path, max_dim: u32) -> Result<String, String> {
        let meta = std::fs::metadata(path).map_err(|e| format!("stat failed: {e}"))?;
        let size = meta.len();
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let clamped_dim = max_dim.clamp(96, 512);
        let h = blake_like_hash(
            path.to_string_lossy().as_bytes(),
            size ^ (mtime << 17) ^ ((clamped_dim as u64) << 41),
        );
        Ok(format!("{h:016x}_{size}_{mtime}_{clamped_dim}"))
    }

    pub fn get_or_generate(&self, path: &Path, max_dim: u32) -> Result<Vec<u8>, String> {
        let clamped_dim = max_dim.clamp(96, 512);
        let key = Self::cache_key_for_file(path, clamped_dim)?;

        // Fast SQLite lookup
        {
            let conn = self.conn.lock();
            let mut stmt = conn
                .prepare_cached("SELECT webp FROM thumbnails WHERE cache_key = ?1")
                .map_err(|e| e.to_string())?;
            if let Ok(blob) = stmt.query_row(params![&key], |row| row.get::<_, Vec<u8>>(0)) {
                if !blob.is_empty() {
                    return Ok(blob);
                }
            }
        }

        // Cache miss -> decode Stage-1 fast -> SIMD resize -> fast WebP encode
        let (frame, _) = decode_file_fast(path)?;
        let (tw, th) = fit_dimensions(frame.width, frame.height, clamped_dim);
        let resized = resize_rgba_simd(&frame.rgba, frame.width, frame.height, tw, th)?;

        let encoder = webp::Encoder::from_rgba(&resized, tw, th);
        let webp_mem = encoder.encode(78.0);
        let bytes = webp_mem.to_vec();

        // Persist asynchronously-friendly quick write + periodic LRU cap pruning
        let now = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let n = self.writes_since_prune.fetch_add(1, Ordering::Relaxed) + 1;
        {
            let conn = self.conn.lock();
            let _ = conn.execute(
                "INSERT OR REPLACE INTO thumbnails (cache_key, width, height, webp, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![&key, tw, th, &bytes, now],
            );
            if n.is_multiple_of(64) {
                let _ = Self::prune_locked(&conn, MAX_THUMB_ROWS);
            }
        }

        Ok(bytes)
    }

    pub fn prune_to_limit(&self, max_rows: i64) -> Result<(), String> {
        let conn = self.conn.lock();
        Self::prune_locked(&conn, max_rows)
    }

    fn prune_locked(conn: &Connection, max_rows: i64) -> Result<(), String> {
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM thumbnails", [], |row| row.get(0))
            .unwrap_or(0);
        if count > max_rows {
            let excess = count - max_rows;
            conn.execute(
                "DELETE FROM thumbnails WHERE cache_key IN (SELECT cache_key FROM thumbnails ORDER BY updated_at ASC LIMIT ?1)",
                params![excess],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn clear(&self) -> Result<(), String> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM thumbnails", [])
            .map_err(|e| e.to_string())?;
        let _ = conn.execute_batch("VACUUM;");
        Ok(())
    }
}

fn fit_dimensions(w: u32, h: u32, max_dim: u32) -> (u32, u32) {
    if w <= max_dim && h <= max_dim {
        return (w.max(1), h.max(1));
    }
    if w >= h {
        let nw = max_dim;
        let nh = ((h as f64 * max_dim as f64) / w.max(1) as f64)
            .round()
            .max(1.0) as u32;
        (nw, nh)
    } else {
        let nh = max_dim;
        let nw = ((w as f64 * max_dim as f64) / h.max(1) as f64)
            .round()
            .max(1.0) as u32;
        (nw, nh)
    }
}
