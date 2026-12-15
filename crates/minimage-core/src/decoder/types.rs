use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum ImageFormatKind {
    Jpeg,
    Png,
    WebP,
    Avif,
    Heic,
    Raw,
    Psd,
    Jxl,
    Tiff,
    Bmp,
    Gif,
    Svg,
    Ico,
    Tga,
    Qoi,
    Unknown,
}

impl ImageFormatKind {
    pub fn display_label(self) -> &'static str {
        match self {
            Self::Jpeg => "JPEG",
            Self::Png => "PNG",
            Self::WebP => "WEBP",
            Self::Avif => "AVIF",
            Self::Heic => "HEIC",
            Self::Raw => "RAW",
            Self::Psd => "PSD",
            Self::Jxl => "JXL",
            Self::Tiff => "TIFF",
            Self::Bmp => "BMP",
            Self::Gif => "GIF",
            Self::Svg => "SVG",
            Self::Ico => "ICO",
            Self::Tga => "TGA",
            Self::Qoi => "QOI",
            Self::Unknown => "IMG",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DecodeStage {
    Stage1Preview,
    Stage2Full,
}

/// 14/16-bit raw Bayer sensor payload ready for `wgpu` DX12 compute demosaicing.
#[derive(Debug, Clone)]
pub struct RawBayerData {
    pub width: u32,
    pub height: u32,
    /// 0 = RGGB, 1 = BGGR, 2 = GRBG, 3 = GBRG
    pub cfa_pattern: u32,
    pub black_level: [f32; 4],
    pub white_level: [f32; 4],
    pub wb_coeffs: [f32; 4],
    pub cam_to_srgb: [[f32; 4]; 3],
    /// EXIF Orientation (1..=8) extracted from RAW metadata so Stage-2 matches Stage-1 upright!
    pub orientation: u32,
    pub pixels: Vec<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PsdLayerSummary {
    pub index: usize,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    pub opacity: u8,
    pub visible: bool,
    pub blend_mode: String,
}

#[derive(Debug, Clone)]
pub struct DecodedFrame {
    pub image_id: String,
    pub path: PathBuf,
    pub format: ImageFormatKind,
    pub width: u32,
    pub height: u32,
    pub original_width: u32,
    pub original_height: u32,
    pub rgba: Arc<Vec<u8>>,
    pub stage: DecodeStage,
    pub decode_ms: f64,
    pub decoder_name: String,
    pub bit_depth: u8,
    pub color_space: String,
    pub has_alpha: bool,
    pub file_size: u64,
    pub raw_bayer: Option<Arc<RawBayerData>>,
    pub icc_profile: Option<Arc<Vec<u8>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecodedImageMeta {
    pub image_id: String,
    pub frame_token: String,
    pub path: String,
    pub file_name: String,
    pub format: ImageFormatKind,
    pub format_label: String,
    pub width: u32,
    pub height: u32,
    pub original_width: u32,
    pub original_height: u32,
    pub stage: DecodeStage,
    pub decode_ms: f64,
    pub decoder_name: String,
    pub bit_depth: u8,
    pub color_space: String,
    pub has_alpha: bool,
    pub file_size: u64,
    pub has_raw_stage2: bool,
    pub is_psd: bool,
    pub folder_index: usize,
    pub folder_total: usize,
}
