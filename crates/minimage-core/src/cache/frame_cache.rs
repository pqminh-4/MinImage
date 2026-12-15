use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use parking_lot::Mutex;

use crate::decoder::types::DecodedFrame;

struct LruEntry {
    frame: Arc<DecodedFrame>,
    byte_size: usize,
    file_size: u64,
    mtime_secs: u64,
    last_used: u64,
}

fn file_stamp(path: &Path) -> Option<(u64, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    let size = meta.len();
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Some((size, mtime))
}

fn frame_byte_size(frame: &DecodedFrame) -> usize {
    let bayer_bytes = frame
        .raw_bayer
        .as_ref()
        .map(|b| b.pixels.len().saturating_mul(std::mem::size_of::<u16>()))
        .unwrap_or(0);
    frame.rgba.len().saturating_add(bayer_bytes)
}

/// Bounded in-memory LRU cache for GPU-ready decoded RGBA frames.
/// Validates `(file_size, mtime)` on hit so externally modified or scrubbed files never serve stale pixels.
pub struct FrameCache {
    max_bytes: usize,
    current_bytes: usize,
    clock: AtomicU64,
    by_path: HashMap<String, LruEntry>,
    by_token: HashMap<String, Arc<DecodedFrame>>,
    token_order: Vec<String>,
}

impl FrameCache {
    pub fn new(max_mb: usize) -> Self {
        Self {
            max_bytes: max_mb.max(128) * 1024 * 1024,
            current_bytes: 0,
            clock: AtomicU64::new(1),
            by_path: HashMap::new(),
            by_token: HashMap::new(),
            token_order: Vec::new(),
        }
    }

    pub fn set_budget_mb(&mut self, max_mb: usize) {
        self.max_bytes = max_mb.max(128) * 1024 * 1024;
        self.evict_if_needed();
    }

    pub fn canonical_key(path: &Path) -> String {
        path.to_string_lossy().to_ascii_lowercase()
    }

    pub fn get_by_path(&mut self, path: &Path) -> Option<Arc<DecodedFrame>> {
        let key = Self::canonical_key(path);
        let current_stamp = file_stamp(path);
        let stale = if let (Some(entry), Some((sz, mt))) = (self.by_path.get(&key), current_stamp) {
            entry.file_size != sz || entry.mtime_secs != mt
        } else {
            false
        };
        if stale {
            if let Some(old) = self.by_path.remove(&key) {
                self.current_bytes = self.current_bytes.saturating_sub(old.byte_size);
            }
            return None;
        }
        let entry = self.by_path.get_mut(&key)?;
        entry.last_used = self.clock.fetch_add(1, Ordering::Relaxed);
        Some(Arc::clone(&entry.frame))
    }

    /// Inserts a decoded frame into the bounded LRU cache without pinning unbounded duplicates in `by_token`.
    pub fn insert_path(&mut self, frame: Arc<DecodedFrame>) -> String {
        let key = Self::canonical_key(&frame.path);
        let byte_size = frame_byte_size(&frame);
        let (file_size, mtime_secs) =
            file_stamp(&frame.path).unwrap_or((frame.file_size, 0));

        if let Some(old) = self.by_path.remove(&key) {
            self.current_bytes = self.current_bytes.saturating_sub(old.byte_size);
        }

        let tick = self.clock.fetch_add(1, Ordering::Relaxed);
        self.current_bytes = self.current_bytes.saturating_add(byte_size);
        let token = format!("f{}_{}", tick, frame.image_id);
        self.by_path.insert(
            key,
            LruEntry {
                frame,
                byte_size,
                file_size,
                mtime_secs,
                last_used: tick,
            },
        );
        self.evict_if_needed();
        token
    }

    /// Explicitly registers a transient RGBA frame under a token (capped at 4 recent tokens).
    pub fn register_token(&mut self, frame: Arc<DecodedFrame>) -> String {
        let tick = self.clock.fetch_add(1, Ordering::Relaxed);
        let token = format!("f{}_{}", tick, frame.image_id);
        self.by_token.insert(token.clone(), frame);
        self.token_order.push(token.clone());

        while self.token_order.len() > 4 {
            let old = self.token_order.remove(0);
            self.by_token.remove(&old);
        }
        token
    }

    pub fn get_by_token(&self, token: &str) -> Option<Arc<DecodedFrame>> {
        self.by_token.get(token).cloned()
    }

    pub fn remove_path(&mut self, path: &Path) {
        let key = Self::canonical_key(path);
        if let Some(old) = self.by_path.remove(&key) {
            self.current_bytes = self.current_bytes.saturating_sub(old.byte_size);
        }
    }

    /// Releases all cached decoded RGBA & RAW Bayer frames to reclaim RAM while idling in tray.
    pub fn clear(&mut self) {
        self.by_path.clear();
        self.by_token.clear();
        self.token_order.clear();
        self.current_bytes = 0;
    }

    pub fn stats(&self) -> (usize, usize, usize) {
        (self.by_path.len(), self.current_bytes, self.max_bytes)
    }

    fn evict_if_needed(&mut self) {
        while self.current_bytes > self.max_bytes && self.by_path.len() > 1 {
            let oldest_key = self
                .by_path
                .iter()
                .min_by_key(|(_, e)| e.last_used)
                .map(|(k, _)| k.clone());
            if let Some(k) = oldest_key {
                if let Some(removed) = self.by_path.remove(&k) {
                    self.current_bytes = self.current_bytes.saturating_sub(removed.byte_size);
                }
            } else {
                break;
            }
        }
    }
}

pub type SharedFrameCache = Arc<Mutex<FrameCache>>;
