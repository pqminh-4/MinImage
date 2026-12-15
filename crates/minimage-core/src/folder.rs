use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::decoder::format::is_supported_image_path;
use crate::platform::shell::natural_cmp;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderItemEntry {
    pub path: PathBuf,
    pub file_name: String,
    pub file_size: u64,
    pub extension: String,
}

/// Scans sibling images using Windows FindNextFile metadata directly (zero extra `stat()` syscalls!).
pub fn scan_folder_entries_fast(dir: &Path) -> Vec<FolderItemEntry> {
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut entries: Vec<FolderItemEntry> = read_dir
        .filter_map(|e| e.ok())
        .filter_map(|entry| {
            let path = entry.path();
            let ft = entry.file_type().ok()?;
            if !ft.is_file() || !is_supported_image_path(&path) {
                return None;
            }
            let file_name = entry.file_name().to_string_lossy().to_string();
            let file_size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            let extension = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_uppercase();
            Some(FolderItemEntry {
                path,
                file_name,
                file_size,
                extension,
            })
        })
        .collect();

    entries.sort_by(|a, b| natural_cmp(&a.file_name, &b.file_name));
    entries
}

pub fn collect_folder_images(dir: &Path, recursive: bool) -> Vec<PathBuf> {
    let mut out = Vec::new();
    walk_dir(dir, recursive, &mut out);
    out.sort_by(|a, b| {
        let sa = a.to_string_lossy();
        let sb = b.to_string_lossy();
        natural_cmp(&sa, &sb)
    });
    out
}

fn walk_dir(dir: &Path, recursive: bool, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(|e| e.ok()) {
        let p = entry.path();
        if p.is_file() && is_supported_image_path(&p) {
            out.push(p);
        } else if recursive && p.is_dir() {
            walk_dir(&p, true, out);
        }
    }
}
