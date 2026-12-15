use std::path::Path;

use crate::decoder::types::ImageFormatKind;

pub const RAW_EXTENSIONS: &[&str] = &[
    "cr2", "cr3", "nef", "nrw", "arw", "srf", "sr2", "dng", "raf", "orf", "rw2", "pef", "srw",
    "erf", "kdc", "dcr", "mrw", "mos", "3fr", "iiq", "x3f",
];

pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "jpe", "jfif", "png", "webp", "avif", "heic", "heif", "hif", "psd", "psb",
    "jxl", "tif", "tiff", "bmp", "gif", "svg", "ico", "tga", "qoi", "cr2", "cr3", "nef", "nrw",
    "arw", "srf", "sr2", "dng", "raf", "orf", "rw2", "pef", "srw", "erf", "kdc", "dcr", "mrw",
    "mos", "3fr", "iiq", "x3f",
];

pub fn extension_lower(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
}

pub fn is_supported_image_path(path: &Path) -> bool {
    let Some(ext) = extension_lower(path) else {
        return false;
    };
    SUPPORTED_EXTENSIONS.iter().any(|&e| e == ext)
}

pub fn is_raw_extension(ext: &str) -> bool {
    RAW_EXTENSIONS.contains(&ext)
}

/// Detects true image container format using magic bytes first, falling back to extension.
pub fn detect_format(bytes: &[u8], path: &Path) -> ImageFormatKind {
    let ext = extension_lower(path).unwrap_or_default();

    // JPEG: FF D8 FF
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return ImageFormatKind::Jpeg;
    }

    // PNG: 89 50 4E 47 0D 0A 1A 0A
    if bytes.len() >= 8 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        return ImageFormatKind::Png;
    }

    // WebP: RIFF....WEBP
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return ImageFormatKind::WebP;
    }

    // PSD / PSB: 8BPS
    if bytes.len() >= 4 && &bytes[0..4] == b"8BPS" {
        return ImageFormatKind::Psd;
    }

    // Fuji RAF
    if bytes.len() >= 15 && &bytes[0..15] == b"FUJIFILMCCD-RAW" {
        return ImageFormatKind::Raw;
    }

    // JPEG XL codestream or container
    if (bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0x0A)
        || (bytes.len() >= 12
            && &bytes[0..12] == b"\x00\x00\x00\x0CJXL \x0D\x0A\x87\x0A")
    {
        return ImageFormatKind::Jxl;
    }

    // ISO-BMFF container (ftyp): AVIF, HEIC/HEIF, Canon CR3
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        let box_len = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
        let scan_end = box_len.min(bytes.len()).min(128);
        let ftyp_slice = &bytes[8..scan_end];
        let major = &bytes[8..12];

        if major == b"crx " || ext == "cr3" {
            return ImageFormatKind::Raw;
        }
        if major == b"avif" || major == b"avis" {
            return ImageFormatKind::Avif;
        }
        if major == b"heic"
            || major == b"heix"
            || major == b"hevc"
            || major == b"hevx"
            || major == b"heif"
        {
            return ImageFormatKind::Heic;
        }
        // Check compatible brands for mif1 / msf1
        for chunk in ftyp_slice.as_chunks::<4>().0 {
            if chunk == b"avif" || chunk == b"avis" {
                return ImageFormatKind::Avif;
            }
            if chunk == b"heic" || chunk == b"heix" || chunk == b"hevc" || chunk == b"heif" {
                return ImageFormatKind::Heic;
            }
        }
        if ext == "avif" {
            return ImageFormatKind::Avif;
        }
        if matches!(ext.as_str(), "heic" | "heif" | "hif")
            || major == b"mif1"
            || major == b"msf1"
        {
            return ImageFormatKind::Heic;
        }
        return ImageFormatKind::Unknown;
    }

    // TIFF / TIFF-based Camera RAW (CR2, NEF, ARW, DNG, ORF, RW2, PEF, SRW)
    if bytes.len() >= 4
        && (&bytes[0..4] == b"II*\x00"
            || &bytes[0..4] == b"MM\x00*"
            || &bytes[0..4] == b"IIRO" // Olympus ORF
            || &bytes[0..4] == b"IIU\x00") // Panasonic RW2
    {
        if is_raw_extension(&ext) {
            return ImageFormatKind::Raw;
        }
        // Canon CR2 signature at bytes 8..10 == "CR"
        if bytes.len() >= 10 && &bytes[8..10] == b"CR" {
            return ImageFormatKind::Raw;
        }
        return ImageFormatKind::Tiff;
    }

    // GIF
    if bytes.len() >= 6 && (&bytes[0..6] == b"GIF87a" || &bytes[0..6] == b"GIF89a") {
        return ImageFormatKind::Gif;
    }

    // BMP
    if bytes.len() >= 2 && &bytes[0..2] == b"BM" {
        return ImageFormatKind::Bmp;
    }

    // QOI
    if bytes.len() >= 4 && &bytes[0..4] == b"qoif" {
        return ImageFormatKind::Qoi;
    }

    // ICO
    if bytes.len() >= 4 && bytes[0] == 0 && bytes[1] == 0 && bytes[2] == 1 && bytes[3] == 0 {
        return ImageFormatKind::Ico;
    }

    // SVG by content prefix (handles XML declaration + leading whitespace)
    let probe_len = bytes.len().min(512);
    if let Ok(head) = std::str::from_utf8(&bytes[..probe_len]) {
        let trimmed = head.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
        if trimmed.starts_with("<svg")
            || (trimmed.starts_with("<?xml") && trimmed.contains("<svg"))
        {
            return ImageFormatKind::Svg;
        }
    }

    // Fallback to extension
    match ext.as_str() {
        "jpg" | "jpeg" | "jpe" | "jfif" => ImageFormatKind::Jpeg,
        "png" => ImageFormatKind::Png,
        "webp" => ImageFormatKind::WebP,
        "avif" => ImageFormatKind::Avif,
        "heic" | "heif" | "hif" => ImageFormatKind::Heic,
        "psd" | "psb" => ImageFormatKind::Psd,
        "jxl" => ImageFormatKind::Jxl,
        "tif" | "tiff" => ImageFormatKind::Tiff,
        "bmp" => ImageFormatKind::Bmp,
        "gif" => ImageFormatKind::Gif,
        "svg" => ImageFormatKind::Svg,
        "ico" => ImageFormatKind::Ico,
        "tga" => ImageFormatKind::Tga,
        "qoi" => ImageFormatKind::Qoi,
        e if is_raw_extension(e) => ImageFormatKind::Raw,
        _ => ImageFormatKind::Unknown,
    }
}
