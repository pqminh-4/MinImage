pub mod ai;
pub mod batch;
pub mod cache;
pub mod decoder;
pub mod folder;
pub mod gpu;
pub mod metadata;
pub mod platform;
pub mod updater;

pub use wgpu;

#[cfg(test)]
mod tests;

use std::path::PathBuf;

pub fn app_data_dir() -> PathBuf {
    directories::ProjectDirs::from("com", "MinImage", "MinImage")
        .map(|d| d.data_local_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from(".minimage"))
}

pub fn models_dir() -> PathBuf {
    app_data_dir().join("models")
}

pub fn thumb_cache_db_path() -> PathBuf {
    app_data_dir().join("cache").join("thumbnails.db")
}

pub fn extract_cli_image_arg<I, S>(args: I) -> Option<PathBuf>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter().skip(1).find_map(|arg| {
        let s = arg.as_ref().trim().trim_matches('"');
        if s.is_empty() || s.starts_with('-') {
            return None;
        }
        let pb = PathBuf::from(s);
        if pb.exists() {
            Some(pb)
        } else {
            None
        }
    })
}
