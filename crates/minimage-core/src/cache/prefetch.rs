use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use rayon::ThreadPool;

use crate::cache::frame_cache::SharedFrameCache;
use crate::decoder::decode_file_fast;

/// Predictive neighbor prefetcher: whenever the user opens image `i`, decodes `i+1`, `i+2`, `i-1`
/// in the background so pressing Arrow Right/Left achieves < 2–5 ms instant swap!
pub struct PrefetchManager {
    pool: ThreadPool,
    generation: Arc<AtomicU64>,
}

impl PrefetchManager {
    pub fn new() -> Self {
        let threads = std::thread::available_parallelism()
            .map(|n| (n.get() / 2).clamp(2, 4))
            .unwrap_or(2);
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .thread_name(|i| format!("minimage-prefetch-{i}"))
            .build()
            .expect("Failed building prefetch rayon pool");

        Self {
            pool,
            generation: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn schedule_neighbors(&self, targets: Vec<PathBuf>, cache: SharedFrameCache) {
        let gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let gen_ref = Arc::clone(&self.generation);

        for path in targets {
            let cache_clone = Arc::clone(&cache);
            let gen_check = Arc::clone(&gen_ref);
            self.pool.spawn(move || {
                if gen_check.load(Ordering::Relaxed) != gen {
                    return;
                }
                // Skip if already warm in LRU cache
                if cache_clone.lock().get_by_path(&path).is_some() {
                    return;
                }
                if let Ok((frame, _)) = decode_file_fast(&path) {
                    if gen_check.load(Ordering::Relaxed) == gen {
                        let _ = cache_clone.lock().insert_path(Arc::new(frame));
                    }
                }
            });
        }
    }
}

impl Default for PrefetchManager {
    fn default() -> Self {
        Self::new()
    }
}
