use std::io::Cursor;
use std::path::Path;

use img_parts::jpeg::markers;
use img_parts::{Bytes, ImageEXIF, ImageICC};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetadataEntry {
    pub group: String,
    pub tag: String,
    pub value: String,
    pub is_sensitive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetadataSummary {
    pub camera_make: Option<String>,
    pub camera_model: Option<String>,
    pub lens_model: Option<String>,
    pub focal_length: Option<String>,
    pub aperture: Option<String>,
    pub shutter_speed: Option<String>,
    pub iso: Option<String>,
    pub exposure_bias: Option<String>,
    pub date_taken: Option<String>,
    pub software: Option<String>,
    pub artist: Option<String>,
    pub copyright: Option<String>,
    pub orientation: u32,
    pub has_gps: bool,
    pub gps_latitude: Option<f64>,
    pub gps_longitude: Option<f64>,
    pub gps_altitude: Option<f64>,
    pub gps_display: Option<String>,
    pub has_exif: bool,
    pub exif_tag_count: usize,
    pub has_xmp: bool,
    pub has_iptc: bool,
    pub has_comments: bool,
    pub has_icc: bool,
    pub icc_bytes: usize,
    pub metadata_bytes: usize,
    /// "safe" | "device" | "gps"
    pub privacy_risk: String,
    pub all_tags: Vec<MetadataEntry>,
}

impl Default for MetadataSummary {
    fn default() -> Self {
        Self {
            camera_make: None,
            camera_model: None,
            lens_model: None,
            focal_length: None,
            aperture: None,
            shutter_speed: None,
            iso: None,
            exposure_bias: None,
            date_taken: None,
            software: None,
            artist: None,
            copyright: None,
            orientation: 1,
            has_gps: false,
            gps_latitude: None,
            gps_longitude: None,
            gps_altitude: None,
            gps_display: None,
            has_exif: false,
            exif_tag_count: 0,
            has_xmp: false,
            has_iptc: false,
            has_comments: false,
            has_icc: false,
            icc_bytes: 0,
            metadata_bytes: 0,
            privacy_risk: "safe".to_string(),
            all_tags: Vec::new(),
        }
    }
}

pub fn inspect_metadata_file(path: &Path) -> Result<MetadataSummary, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Failed reading file for metadata: {e}"))?;
    Ok(inspect_metadata_bytes(&bytes))
}

pub fn inspect_metadata_bytes(bytes: &[u8]) -> MetadataSummary {
    let mut summary = MetadataSummary::default();

    // 1. Inspect container chunks (JPEG / PNG / WebP) for exact metadata byte sizes, XMP, IPTC, ICC
    inspect_container_segments(bytes, &mut summary);

    // 2. Parse rich EXIF & GPS fields via kamadak-exif
    let mut cursor = Cursor::new(bytes);
    if let Ok(exif_data) = exif::Reader::new().read_from_container(&mut cursor) {
        let mut lat_vals: Option<[f64; 3]> = None;
        let mut lat_ref: Option<String> = None;
        let mut lon_vals: Option<[f64; 3]> = None;
        let mut lon_ref: Option<String> = None;
        let mut alt_val: Option<f64> = None;
        let mut alt_ref: u32 = 0;

        for field in exif_data.fields() {
            summary.exif_tag_count += 1;
            let tag_name = field.tag.to_string();
            let val_str = field.display_value().with_unit(&exif_data).to_string();
            let clean_val = val_str.trim().trim_matches('"').to_string();

            let is_gps_tag = tag_name.starts_with("GPS");
            let is_sensitive = is_gps_tag
                || matches!(
                    field.tag,
                    exif::Tag::Make
                        | exif::Tag::Model
                        | exif::Tag::BodySerialNumber
                        | exif::Tag::LensSerialNumber
                        | exif::Tag::Artist
                        | exif::Tag::Software
                        | exif::Tag::DateTimeOriginal
                        | exif::Tag::DateTime
                        | exif::Tag::CameraOwnerName
                );

            let group = if is_gps_tag {
                "GPS".to_string()
            } else if matches!(
                field.tag,
                exif::Tag::Make
                    | exif::Tag::Model
                    | exif::Tag::LensModel
                    | exif::Tag::FocalLength
                    | exif::Tag::FNumber
                    | exif::Tag::ExposureTime
                    | exif::Tag::PhotographicSensitivity
                    | exif::Tag::ExposureBiasValue
            ) {
                "Camera".to_string()
            } else {
                "EXIF".to_string()
            };

            if summary.all_tags.len() < 128 && !clean_val.is_empty() {
                summary.all_tags.push(MetadataEntry {
                    group,
                    tag: tag_name.clone(),
                    value: truncate_display(&clean_val, 140),
                    is_sensitive,
                });
            }

            if field.ifd_num != exif::In::PRIMARY {
                continue;
            }

            match field.tag {
                exif::Tag::Make => summary.camera_make = Some(clean_val),
                exif::Tag::Model => summary.camera_model = Some(clean_val),
                exif::Tag::LensModel => summary.lens_model = Some(clean_val),
                exif::Tag::FocalLength => summary.focal_length = Some(clean_val),
                exif::Tag::FNumber => summary.aperture = Some(clean_val),
                exif::Tag::ExposureTime => summary.shutter_speed = Some(clean_val),
                exif::Tag::PhotographicSensitivity => {
                    summary.iso = Some(format!("ISO {}", clean_val))
                }
                exif::Tag::ExposureBiasValue => summary.exposure_bias = Some(clean_val),
                exif::Tag::DateTimeOriginal => summary.date_taken = Some(clean_val),
                exif::Tag::DateTime if summary.date_taken.is_none() => {
                    summary.date_taken = Some(clean_val)
                }
                exif::Tag::Software => summary.software = Some(clean_val),
                exif::Tag::Artist => summary.artist = Some(clean_val),
                exif::Tag::Copyright => summary.copyright = Some(clean_val),
                exif::Tag::Orientation => {
                    if let Some(o) = field.value.get_uint(0) {
                        summary.orientation = o;
                    }
                }
                exif::Tag::GPSLatitude => lat_vals = extract_dms(&field.value),
                exif::Tag::GPSLatitudeRef => lat_ref = Some(clean_val),
                exif::Tag::GPSLongitude => lon_vals = extract_dms(&field.value),
                exif::Tag::GPSLongitudeRef => lon_ref = Some(clean_val),
                exif::Tag::GPSAltitude => {
                    if let exif::Value::Rational(ref v) = field.value {
                        if let Some(r) = v.first() {
                            if r.denom != 0 {
                                alt_val = Some(r.num as f64 / r.denom as f64);
                            }
                        }
                    }
                }
                exif::Tag::GPSAltitudeRef => {
                    if let Some(v) = field.value.get_uint(0) {
                        alt_ref = v;
                    }
                }
                _ => {}
            }
        }

        if let (Some(la), Some(lo)) = (lat_vals, lon_vals) {
            let mut lat = la[0] + la[1] / 60.0 + la[2] / 3600.0;
            let mut lon = lo[0] + lo[1] / 60.0 + lo[2] / 3600.0;
            if lat_ref
                .as_deref()
                .map(|s| s.eq_ignore_ascii_case("S"))
                .unwrap_or(false)
            {
                lat = -lat;
            }
            if lon_ref
                .as_deref()
                .map(|s| s.eq_ignore_ascii_case("W"))
                .unwrap_or(false)
            {
                lon = -lon;
            }
            summary.has_gps = true;
            summary.gps_latitude = Some(lat);
            summary.gps_longitude = Some(lon);
            summary.gps_altitude = alt_val.map(|a| if alt_ref == 1 { -a } else { a });
            summary.gps_display = Some(format!(
                "{:.5}° {}, {:.5}° {}",
                lat.abs(),
                if lat >= 0.0 { "N" } else { "S" },
                lon.abs(),
                if lon >= 0.0 { "E" } else { "W" }
            ));
        }
    }

    summary.has_exif = summary.has_exif || summary.exif_tag_count > 0;
    summary.privacy_risk = if summary.has_gps {
        "gps".to_string()
    } else if summary.has_exif || summary.has_xmp || summary.has_iptc || summary.has_comments {
        "device".to_string()
    } else {
        "safe".to_string()
    };

    summary
}

fn inspect_container_segments(bytes: &[u8], summary: &mut MetadataSummary) {
    let b = Bytes::copy_from_slice(bytes);

    // JPEG container inspection
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
        if let Ok(jpeg) = img_parts::jpeg::Jpeg::from_bytes(b) {
            if let Some(icc) = jpeg.icc_profile() {
                summary.has_icc = true;
                summary.icc_bytes = icc.len();
            }
            if let Some(exif_seg) = jpeg.exif() {
                summary.has_exif = true;
                summary.metadata_bytes += exif_seg.len();
            }
            for seg in jpeg.segments() {
                let contents = seg.contents();
                match seg.marker() {
                    markers::APP1 => {
                        if contents.starts_with(b"http://ns.adobe.com/xap/")
                            || contents.starts_with(b"http://ns.adobe.com/xmp/")
                        {
                            summary.has_xmp = true;
                            summary.metadata_bytes += contents.len();
                        }
                    }
                    markers::APP13 => {
                        summary.has_iptc = true;
                        summary.metadata_bytes += contents.len();
                    }
                    markers::COM => {
                        summary.has_comments = true;
                        summary.metadata_bytes += contents.len();
                    }
                    _ => {}
                }
            }
        }
        return;
    }

    // PNG container inspection
    if bytes.len() >= 8 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        if let Ok(png) = img_parts::png::Png::from_bytes(b) {
            if let Some(icc) = png.icc_profile() {
                summary.has_icc = true;
                summary.icc_bytes = icc.len();
            }
            for chunk in png.chunks() {
                let kind = chunk.kind();
                match &kind {
                    b"eXIf" => {
                        summary.has_exif = true;
                        summary.metadata_bytes += chunk.contents().len();
                    }
                    b"tEXt" | b"iTXt" | b"zTXt" => {
                        let contents = chunk.contents();
                        if contents.starts_with(b"XML:com.adobe.xmp") {
                            summary.has_xmp = true;
                        } else {
                            summary.has_comments = true;
                        }
                        summary.metadata_bytes += contents.len();
                    }
                    b"tIME" => {
                        summary.has_comments = true;
                        summary.metadata_bytes += chunk.contents().len();
                    }
                    _ => {}
                }
            }
        }
        return;
    }

    // WebP container inspection
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        if let Ok(webp) = img_parts::webp::WebP::from_bytes(b) {
            if let Some(icc) = webp.icc_profile() {
                summary.has_icc = true;
                summary.icc_bytes = icc.len();
            }
            if let Some(ex) = webp.exif() {
                summary.has_exif = true;
                summary.metadata_bytes += ex.len();
            }
            for chunk in webp.chunks() {
                if chunk.id() == *b"XMP " {
                    summary.has_xmp = true;
                    summary.metadata_bytes += chunk.content().len() as usize;
                }
            }
        }
    }
}

fn extract_dms(value: &exif::Value) -> Option<[f64; 3]> {
    let exif::Value::Rational(ref rats) = value else {
        return None;
    };
    if rats.len() < 3 {
        return None;
    }
    let to_f = |r: &exif::Rational| -> Option<f64> {
        if r.denom == 0 {
            None
        } else {
            Some(r.num as f64 / r.denom as f64)
        }
    };
    Some([to_f(&rats[0])?, to_f(&rats[1])?, to_f(&rats[2])?])
}

fn truncate_display(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars).collect();
        out.push('…');
        out
    }
}
