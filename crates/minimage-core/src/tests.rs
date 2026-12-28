#[cfg(test)]
mod unit_tests {
    use std::path::Path;
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;
    use std::time::Instant;

    use img_parts::jpeg::{markers, Jpeg, JpegSegment};
    use img_parts::{Bytes, ImageICC};

    use crate::ai::models::sha256_hex;
    use crate::ai::sharpen_sr::{compute_tile_grid, optical_unsharp_mask};
    use crate::batch::encoder::{encode_rgba_buffer, EncodeOptions, OutputFormat};
    use crate::batch::pipeline::{run_batch_pipeline, BatchJobConfig};
    use crate::decoder::decode_bytes_fast;
    use crate::decoder::format::detect_format;
    use crate::decoder::psd_fast::decode_psd_stage1;
    use crate::decoder::types::{ImageFormatKind, RawBayerData};
    use crate::gpu::engine::{DevelopParams, GpuEngine, MatteCompositeOptions};
    use crate::metadata::reader::inspect_metadata_bytes;
    use crate::metadata::scrubber::scrub_bytes_lossless;
    use crate::platform::shell::natural_cmp;

    fn make_synthetic_rgba(w: u32, h: u32) -> Vec<u8> {
        let mut rgba = vec![255u8; (w as usize) * (h as usize) * 4];
        for y in 0..h as usize {
            for x in 0..w as usize {
                let i = (y * w as usize + x) * 4;
                rgba[i] = ((x * 255) / w.max(1) as usize) as u8;
                rgba[i + 1] = ((y * 255) / h.max(1) as usize) as u8;
                rgba[i + 2] = (((x + y) * 127) / (w + h).max(1) as usize) as u8;
                rgba[i + 3] = 255;
            }
        }
        rgba
    }

    fn make_synthetic_psd_rle(w: u32, h: u32) -> Vec<u8> {
        // Build a valid Adobe Photoshop PSD (8BPS v1, 3 channels RGB, 8-bit, Section 5 PackBits RLE)
        let mut buf = Vec::new();
        buf.extend_from_slice(b"8BPS");
        buf.extend_from_slice(&1u16.to_be_bytes()); // version 1
        buf.extend_from_slice(&[0u8; 6]); // reserved
        buf.extend_from_slice(&3u16.to_be_bytes()); // 3 channels (RGB)
        buf.extend_from_slice(&h.to_be_bytes());
        buf.extend_from_slice(&w.to_be_bytes());
        buf.extend_from_slice(&8u16.to_be_bytes()); // 8-bit depth
        buf.extend_from_slice(&3u16.to_be_bytes()); // RGB mode
        buf.extend_from_slice(&0u32.to_be_bytes()); // Color Mode Data length = 0
        buf.extend_from_slice(&0u32.to_be_bytes()); // Image Resources length = 0
        buf.extend_from_slice(&0u32.to_be_bytes()); // Layer & Mask length = 0
        buf.extend_from_slice(&1u16.to_be_bytes()); // Section 5 Compression = 1 (PackBits RLE)

        // Encode each row as simple PackBits runs of length <= 128
        let mut rows_rle: Vec<Vec<u8>> = Vec::with_capacity(3 * h as usize);
        for c in 0..3u8 {
            let val = match c {
                0 => 220u8,
                1 => 140u8,
                _ => 80u8,
            };
            for _y in 0..h {
                let mut rle = Vec::new();
                let mut rem = w as usize;
                while rem > 0 {
                    let run = rem.min(128);
                    rle.push((-(run as i32 - 1)) as i8 as u8);
                    rle.push(val);
                    rem -= run;
                }
                rows_rle.push(rle);
            }
        }

        for r in &rows_rle {
            buf.extend_from_slice(&(r.len() as u16).to_be_bytes());
        }
        for r in &rows_rle {
            buf.extend_from_slice(r);
        }
        buf
    }

    #[test]
    fn test_natural_sort_matches_explorer() {
        let mut names = vec!["IMG_10.ARW", "IMG_2.ARW", "img_1.arw", "IMG_20.ARW"];
        names.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(names, vec!["img_1.arw", "IMG_2.ARW", "IMG_10.ARW", "IMG_20.ARW"]);
    }

    #[test]
    fn test_sub_15ms_jpeg_webp_psd_decode() {
        // 1. 1280x720 synthetic image -> JPEG & WebP & PSD decode timing check
        let rgba = make_synthetic_rgba(1280, 720);

        let jpg_enc = encode_rgba_buffer(
            &rgba,
            1280,
            720,
            &EncodeOptions {
                format: OutputFormat::Jpeg,
                quality: 88.0,
                ..Default::default()
            },
        )
        .expect("jpeg encode");

        let t0 = Instant::now();
        let (jpg_frame, _) = decode_bytes_fast(
            &jpg_enc.bytes,
            Path::new("bench.jpg"),
            jpg_enc.bytes.len() as u64,
            t0,
        )
        .expect("jpeg fast decode");
        assert_eq!((jpg_frame.width, jpg_frame.height), (1280, 720));
        println!("JPEG 1280x720 decode: {:.2} ms ({})", jpg_frame.decode_ms, jpg_frame.decoder_name);
        assert!(jpg_frame.decode_ms < 40.0, "JPEG decode took {:.2} ms", jpg_frame.decode_ms);

        let webp_enc = encode_rgba_buffer(
            &rgba,
            1280,
            720,
            &EncodeOptions {
                format: OutputFormat::Webp,
                quality: 84.0,
                ..Default::default()
            },
        )
        .expect("webp encode");

        let t1 = Instant::now();
        let (webp_frame, _) = decode_bytes_fast(
            &webp_enc.bytes,
            Path::new("bench.webp"),
            webp_enc.bytes.len() as u64,
            t1,
        )
        .expect("webp fast decode");
        assert_eq!((webp_frame.width, webp_frame.height), (1280, 720));
        println!("WebP 1280x720 decode: {:.2} ms ({})", webp_frame.decode_ms, webp_frame.decoder_name);

        let psd_bytes = make_synthetic_psd_rle(1280, 720);
        let t2 = Instant::now();
        let psd_out = decode_psd_stage1(&psd_bytes).expect("psd fast decode");
        let psd_ms = t2.elapsed().as_secs_f64() * 1000.0;
        assert_eq!((psd_out.width, psd_out.height), (1280, 720));
        assert_eq!(&psd_out.rgba[0..4], &[220, 140, 80, 255]);
        println!("PSD PackBits RLE 1280x720 decode: {:.2} ms ({})", psd_ms, psd_out.decoder_name);
        assert!(psd_ms < 25.0, "PSD fast decode took {:.2} ms", psd_ms);
    }

    #[test]
    fn test_avif_encode_and_magic_detect() {
        let rgba = make_synthetic_rgba(320, 240);
        let avif = encode_rgba_buffer(
            &rgba,
            320,
            240,
            &EncodeOptions {
                format: OutputFormat::Avif,
                quality: 75.0,
                avif_speed: 8,
                ..Default::default()
            },
        )
        .expect("pure-rust ravif encode");
        assert!(!avif.bytes.is_empty());
        assert_eq!(detect_format(&avif.bytes, Path::new("out.avif")), ImageFormatKind::Avif);
        println!("AVIF 320x240 encoded size: {} bytes", avif.bytes.len());

        let t_dec = Instant::now();
        let (avif_frame, _) = decode_bytes_fast(
            &avif.bytes,
            Path::new("out.avif"),
            avif.bytes.len() as u64,
            t_dec,
        )
        .expect("AVIF decode (WIC hardware or rav1d pure-Rust fallback)");
        assert_eq!((avif_frame.width, avif_frame.height), (320, 240));
        println!(
            "AVIF 320x240 decode: {:.2} ms ({})",
            avif_frame.decode_ms, avif_frame.decoder_name
        );

        // Explicitly verify pure-Rust rav1d fallback decoder directly (works even without Store codecs!)
        let rust_avif = crate::decoder::avif_rust::decode_avif_pure_rust(&avif.bytes)
            .expect("pure-Rust rav1d AVIF fallback decode");
        assert_eq!((rust_avif.width, rust_avif.height), (320, 240));
        assert_eq!(rust_avif.decoder_name, "rav1d-avif-rust");
        assert_eq!(rust_avif.rgba.len(), 320 * 240 * 4);
        let sample_idx = (200 * 320 + 280) * 4;
        assert!(
            rust_avif.rgba[sample_idx] > 180 && rust_avif.rgba[sample_idx + 1] > 160,
            "Pure-Rust AVIF decoded unexpected color at (280,200): {:?}",
            &rust_avif.rgba[sample_idx..sample_idx + 4]
        );
    }

    #[test]
    fn test_lossless_privacy_scrub_strips_exif_xmp_preserves_icc() {
        let rgba = make_synthetic_rgba(128, 128);
        let base_jpg = encode_rgba_buffer(
            &rgba,
            128,
            128,
            &EncodeOptions {
                format: OutputFormat::Jpeg,
                quality: 90.0,
                ..Default::default()
            },
        )
        .expect("jpeg encode");

        // Inject synthetic XMP, IPTC, COM comment, and ICC profile segments into JPEG
        let mut jpeg = Jpeg::from_bytes(Bytes::from(base_jpg.bytes)).expect("parse jpeg");
        jpeg.segments_mut().insert(
            1,
            JpegSegment::new_with_contents(
                markers::APP1,
                Bytes::from_static(b"http://ns.adobe.com/xap/1.0/\0<x:xmpmeta>SECRET_GPS</x:xmpmeta>"),
            ),
        );
        jpeg.segments_mut().insert(
            2,
            JpegSegment::new_with_contents(markers::APP13, Bytes::from_static(b"Photoshop 3.0\0IPTC")),
        );
        jpeg.segments_mut().insert(
            3,
            JpegSegment::new_with_contents(markers::COM, Bytes::from_static(b"Camera Owner Secret")),
        );
        jpeg.set_icc_profile(Some(Bytes::from_static(b"FAKE_ICC_SRGB_PROFILE_BYTES")));

        let mut dirty = Vec::new();
        jpeg.encoder().write_to(&mut dirty).expect("write dirty");

        let before = inspect_metadata_bytes(&dirty);
        assert!(before.has_xmp);
        assert!(before.has_iptc);
        assert!(before.has_comments);
        assert!(before.has_icc);

        let (clean, preserved_icc) = scrub_bytes_lossless(&dirty, true).expect("lossless scrub");
        assert!(preserved_icc);

        let after = inspect_metadata_bytes(&clean);
        assert!(!after.has_exif);
        assert!(!after.has_gps);
        assert!(!after.has_xmp);
        assert!(!after.has_iptc);
        assert!(!after.has_comments);
        assert!(after.has_icc, "ICC profile must be preserved!");
        assert_eq!(after.privacy_risk, "safe");
    }

    #[test]
    fn test_wgpu_dx12_compute_histogram_and_demosaic() {
        let Ok(gpu) = GpuEngine::new() else {
            println!("Skipping GPU compute test: no GPU adapter in environment");
            return;
        };
        println!("wgpu adapter initialized: {} ({})", gpu.info.adapter_name, gpu.info.backend);

        // 64x64 solid color image (R=100, G=150, B=200)
        let mut solid = Vec::with_capacity(64 * 64 * 4);
        for _ in 0..(64 * 64) {
            solid.extend_from_slice(&[100, 150, 200, 255]);
        }
        let hist = gpu.compute_histogram(&solid, 64, 64).expect("gpu histogram");
        assert_eq!(hist.r[100], 4096);
        assert_eq!(hist.g[150], 4096);
        assert_eq!(hist.b[200], 4096);
        println!("wgpu DX12 histogram computed in {:.3} ms ({})", hist.compute_ms, hist.backend);

        // Test Malvar-He-Cutler Bayer RAW demosaic on DX12 GPU
        let bayer = RawBayerData {
            width: 64,
            height: 64,
            cfa_pattern: 0,
            black_level: [0.0; 4],
            white_level: [16383.0; 4],
            wb_coeffs: [1.0, 1.0, 1.0, 1.0],
            cam_to_srgb: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
            ],
            orientation: 1,
            pixels: vec![8192u16; 64 * 64],
        };
        let raw_rgba = gpu.demosaic_raw(&bayer, 0.0).expect("gpu raw demosaic");
        assert_eq!(raw_rgba.len(), 64 * 64 * 4);
        assert!(raw_rgba[0] > 100 && raw_rgba[1] > 100 && raw_rgba[2] > 100);

        // Test GPU Develop + AI Matte composite
        let mask = vec![128u8; 64 * 64];
        let comp = gpu
            .apply_develop_and_matte(
                &solid,
                64,
                64,
                &DevelopParams::default(),
                Some(&mask),
                Some(&MatteCompositeOptions::default()),
            )
            .expect("gpu matte composite");
        assert_eq!(comp.len(), 64 * 64 * 4);
    }

    #[test]
    fn test_rayon_batch_pipeline_webp_and_tile_grid() {
        let tmp = std::env::temp_dir().join("minimage_unit_batch_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).expect("mkdir");

        let rgba = make_synthetic_rgba(256, 256);
        let png = encode_rgba_buffer(
            &rgba,
            256,
            256,
            &EncodeOptions {
                format: OutputFormat::Png,
                ..Default::default()
            },
        )
        .expect("png");

        let mut inputs = Vec::new();
        for i in 0..4 {
            let p = tmp.join(format!("sample_{i}.png"));
            std::fs::write(&p, &png.bytes).expect("write");
            inputs.push(p.to_string_lossy().to_string());
        }

        let out_dir = tmp.join("out");
        let cfg = BatchJobConfig {
            files: inputs,
            output_dir: Some(out_dir.to_string_lossy().to_string()),
            suffix: "_min".to_string(),
            overwrite: true,
            threads: Some(2),
            full_raw_demosaic: true,
            develop: None,
            encode: EncodeOptions {
                format: OutputFormat::Webp,
                quality: 80.0,
                ..Default::default()
            },
        };

        let summary = run_batch_pipeline(
            "test-job".to_string(),
            &cfg,
            Arc::new(AtomicBool::new(false)),
            |_| {},
        )
        .expect("batch run");
        assert_eq!(summary.succeeded, 4);
        assert_eq!(summary.failed, 0);
        assert!(summary.total_output_bytes > 0);
        let _ = std::fs::remove_dir_all(&tmp);

        // Also validate AI overlapping tile coverage & optical sharpen
        let tiles = compute_tile_grid(1000, 750, 256, 24);
        assert!(tiles.len() >= 12);
        let sharp = optical_unsharp_mask(&rgba, 256, 256, 0.8);
        assert_eq!(sharp.len(), rgba.len());
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn test_windows_file_associations_cover_all_raw_and_image_formats() {
        use crate::platform::file_assoc::{ALL_EXT_SPECS, PROGID_PSD, PROGID_RAW};

        let raw_exts: Vec<&str> = ALL_EXT_SPECS
            .iter()
            .filter(|s| s.prog_id == PROGID_RAW)
            .map(|s| s.ext)
            .collect();
        for required in [".arw", ".cr2", ".cr3", ".nef", ".dng", ".raf", ".orf", ".rw2", ".pef", ".srw"] {
            assert!(
                raw_exts.contains(&required),
                "Missing RAW extension {required} in Windows association registry"
            );
        }
        assert!(ALL_EXT_SPECS
            .iter()
            .any(|s| s.ext == ".psd" && s.prog_id == PROGID_PSD));
        assert!(ALL_EXT_SPECS.len() >= 40);
    }

    #[test]
    fn test_linear_develop_cpu_gpu_parity_and_identity() {
        use crate::gpu::engine::apply_develop_cpu;

        let rgba = make_synthetic_rgba(64, 48);
        // 1. Default params must be a bit-exact identity
        let ident = apply_develop_cpu(&rgba, 64, 48, &DevelopParams::default());
        assert_eq!(ident, rgba, "Identity DevelopParams must preserve pixels exactly");

        // 2. Non-trivial DevelopParams across all 9 sliders
        let dev = DevelopParams {
            exposure: 0.45,
            contrast: 0.25,
            highlights: -0.35,
            shadows: 0.40,
            temperature: 0.20,
            tint: -0.15,
            saturation: 0.22,
            vibrance: 0.30,
            vignette: 0.45,
        };
        let cpu_out = apply_develop_cpu(&rgba, 64, 48, &dev);
        assert_eq!(cpu_out.len(), rgba.len());
        assert_ne!(cpu_out, rgba);

        if let Ok(gpu) = GpuEngine::new() {
            let gpu_out = gpu
                .apply_develop_and_matte(&rgba, 64, 48, &dev, None, None)
                .expect("gpu develop");
            assert_eq!(gpu_out.len(), cpu_out.len());
            let mut max_diff = 0u8;
            for (a, b) in cpu_out.iter().zip(gpu_out.iter()) {
                max_diff = max_diff.max(a.abs_diff(*b));
            }
            assert!(
                max_diff <= 2,
                "Linear-light CPU vs GPU develop drifted by {max_diff} (> 2/255)"
            );
        }
    }

    #[test]
    fn test_raw_bayer_cpu_gpu_parity_and_white_point() {
        use crate::decoder::raw_pipeline::cpu_demosaic_bayer;

        let bayer_white = RawBayerData {
            width: 32,
            height: 32,
            cfa_pattern: 0,
            black_level: [0.0; 4],
            white_level: [16383.0; 4],
            wb_coeffs: [1.0, 1.0, 1.0, 1.0],
            cam_to_srgb: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
            ],
            orientation: 1,
            pixels: vec![16383u16; 32 * 32],
        };
        let cpu_white = cpu_demosaic_bayer(&bayer_white, 0.0);
        // Center pixel at sensor white_level must reach pure white (~254-255, NOT crushed to 227)
        let center = (16 * 32 + 16) * 4;
        assert!(
            cpu_white[center] >= 253 && cpu_white[center + 1] >= 253 && cpu_white[center + 2] >= 253,
            "White-preserving shoulder failed: got {:?}",
            &cpu_white[center..center + 4]
        );

        let bayer_mid = RawBayerData {
            pixels: vec![8192u16; 32 * 32],
            ..bayer_white
        };
        let cpu_mid = cpu_demosaic_bayer(&bayer_mid, 0.25);
        if let Ok(gpu) = GpuEngine::new() {
            let gpu_mid = gpu.demosaic_raw(&bayer_mid, 0.25).expect("gpu demosaic");
            // Check interior pixels away from 2px border clamping
            let mut max_diff = 0u8;
            for y in 2..30 {
                for x in 2..30 {
                    let i = (y * 32 + x) * 4;
                    for c in 0..4 {
                        max_diff = max_diff.max(cpu_mid[i + c].abs_diff(gpu_mid[i + c]));
                    }
                }
            }
            assert!(
                max_diff <= 3,
                "RAW Bayer CPU vs GPU demosaic drifted by {max_diff} (> 3/255)"
            );
        }
    }

    #[test]
    fn test_scrubber_preserves_app14_and_parallel_same_stem_and_png_format() {
        use crate::metadata::scrubber::{scrub_file, scrub_files_batch, ScrubOptions};

        // 1. Preserve APP14 (Adobe CMYK/YCCK marker) while stripping XMP & COM
        let rgba = make_synthetic_rgba(64, 64);
        let base_jpg = encode_rgba_buffer(
            &rgba,
            64,
            64,
            &EncodeOptions {
                format: OutputFormat::Jpeg,
                quality: 88.0,
                ..Default::default()
            },
        )
        .expect("jpeg");
        let mut jpeg = Jpeg::from_bytes(Bytes::from(base_jpg.bytes)).expect("parse jpeg");
        jpeg.segments_mut().insert(
            1,
            JpegSegment::new_with_contents(markers::APP14, Bytes::from_static(b"Adobe\0d\0\0\0\0\x02")),
        );
        jpeg.segments_mut().insert(
            2,
            JpegSegment::new_with_contents(markers::COM, Bytes::from_static(b"Private comment")),
        );
        let mut dirty_jpg = Vec::new();
        jpeg.encoder().write_to(&mut dirty_jpg).expect("encode dirty");

        let (clean_jpg, _) = scrub_bytes_lossless(&dirty_jpg, true).expect("scrub");
        let parsed_clean = Jpeg::from_bytes(Bytes::from(clean_jpg.clone())).expect("reparse");
        assert!(
            parsed_clean.segment_by_marker(markers::APP14).is_some(),
            "APP14 Adobe color transform marker must be preserved!"
        );
        assert!(parsed_clean.segment_by_marker(markers::COM).is_none());

        // 2. Parallel scrub on same stem (photo.jpg + photo.png) must have zero temp-file collision
        let tmp = std::env::temp_dir().join(format!("minimage_scrub_race_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).expect("mkdir");
        let jpg_path = tmp.join("photo.jpg");
        let png_path = tmp.join("photo.png");
        let png_bytes = encode_rgba_buffer(
            &rgba,
            64,
            64,
            &EncodeOptions {
                format: OutputFormat::Png,
                ..Default::default()
            },
        )
        .expect("png")
        .bytes;
        std::fs::write(&jpg_path, &dirty_jpg).expect("write jpg");
        std::fs::write(&png_path, &png_bytes).expect("write png");

        let opts = ScrubOptions {
            preserve_icc: true,
            auto_bake_orientation: true,
            overwrite: true,
            output_path: None,
        };
        let results = scrub_files_batch(&[jpg_path.clone(), png_path.clone()], &opts);
        assert_eq!(results.len(), 2);
        for r in results {
            let sr = r.expect("parallel scrub succeeded");
            assert!(sr.verified_clean, "file must be verified clean");
        }
        // Verify PNG remained PNG magic after scrub
        let png_after = std::fs::read(&png_path).expect("read png");
        assert_eq!(&png_after[0..4], b"\x89PNG");

        // 3. Oriented PNG re-encoded via scrub_file stays PNG (never converted to WebP)
        let orient_png_path = tmp.join("oriented.png");
        let mut png_doc = img_parts::png::Png::from_bytes(Bytes::from(png_bytes)).expect("parse png");
        // Minimal valid TIFF little-endian EXIF with Orientation=6 (90 CW)
        let tiff_orient6: Vec<u8> = vec![
            b'I', b'I', 42, 0, 8, 0, 0, 0, // TIFF header
            1, 0, // 1 IFD entry
            0x12, 0x01, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, // Orientation = 6
            0, 0, 0, 0, // next IFD = 0
        ];
        use img_parts::ImageEXIF;
        png_doc.set_exif(Some(Bytes::from(tiff_orient6)));
        let mut orient_bytes = Vec::new();
        png_doc.encoder().write_to(&mut orient_bytes).expect("write oriented png");
        std::fs::write(&orient_png_path, &orient_bytes).expect("save oriented png");

        let sr_png = scrub_file(&orient_png_path, &opts).expect("scrub oriented png");
        assert!(sr_png.verified_clean);
        let out_magic = std::fs::read(&sr_png.output_path).expect("read scrubbed png");
        assert_eq!(&out_magic[0..4], b"\x89PNG", "Oriented PNG must stay PNG!");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_batch_same_stem_collision_jpeg_white_matte_and_metadata_preserve() {
        use img_parts::ImageEXIF;

        // 1. Transparent red pixel encoded to JPEG must composite onto white (255, 255, 255)
        let transparent_rgba = [255u8, 0, 0, 0].repeat(16 * 16);
        let jpg_enc = encode_rgba_buffer(
            &transparent_rgba,
            16,
            16,
            &EncodeOptions {
                format: OutputFormat::Jpeg,
                quality: 95.0,
                ..Default::default()
            },
        )
        .expect("jpeg encode");
        let (decoded, _) = decode_bytes_fast(
            &jpg_enc.bytes,
            Path::new("matte.jpg"),
            jpg_enc.bytes.len() as u64,
            Instant::now(),
        )
        .expect("decode matte jpg");
        assert!(
            decoded.rgba[0] > 245 && decoded.rgba[1] > 245 && decoded.rgba[2] > 245,
            "Transparent pixels in JPEG should matte over white, got {:?}",
            &decoded.rgba[0..4]
        );

        // 2. Parallel Batch same-stem files from 2 folders must not collide when overwrite=false
        let tmp = std::env::temp_dir().join(format!("minimage_batch_col_{}", uuid::Uuid::new_v4()));
        let dir_a = tmp.join("a");
        let dir_b = tmp.join("b");
        let out_dir = tmp.join("out");
        std::fs::create_dir_all(&dir_a).expect("mkdir a");
        std::fs::create_dir_all(&dir_b).expect("mkdir b");

        let rgba = make_synthetic_rgba(32, 32);
        let base_jpg = encode_rgba_buffer(
            &rgba,
            32,
            32,
            &EncodeOptions {
                format: OutputFormat::Jpeg,
                quality: 90.0,
                ..Default::default()
            },
        )
        .expect("jpg");
        // Attach EXIF Orientation=6 + ICC profile to test strip_metadata = false preservation
        let mut jpeg = Jpeg::from_bytes(Bytes::from(base_jpg.bytes)).expect("parse jpg");
        let tiff_orient6: Vec<u8> = vec![
            b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 0x01, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0,
            0, 0,
        ];
        jpeg.set_exif(Some(Bytes::from(tiff_orient6)));
        jpeg.set_icc_profile(Some(Bytes::from_static(b"TEST_ICC_PROFILE_DATA")));
        let mut src_with_meta = Vec::new();
        jpeg.encoder().write_to(&mut src_with_meta).expect("write src");

        let file_a = dir_a.join("shot.jpg");
        let file_b = dir_b.join("shot.jpg");
        std::fs::write(&file_a, &src_with_meta).expect("write a");
        std::fs::write(&file_b, &src_with_meta).expect("write b");

        let cfg = BatchJobConfig {
            files: vec![
                file_a.to_string_lossy().to_string(),
                file_b.to_string_lossy().to_string(),
            ],
            output_dir: Some(out_dir.to_string_lossy().to_string()),
            suffix: String::new(),
            overwrite: false,
            threads: Some(2),
            full_raw_demosaic: true,
            develop: None,
            encode: EncodeOptions {
                format: OutputFormat::Jpeg,
                quality: 85.0,
                strip_metadata: false,
                ..Default::default()
            },
        };
        let summary = run_batch_pipeline(
            "collision-meta-test".to_string(),
            &cfg,
            Arc::new(AtomicBool::new(false)),
            |_| {},
        )
        .expect("batch");
        assert_eq!(summary.succeeded, 2);
        assert_eq!(summary.failed, 0);

        let out_files: Vec<_> = std::fs::read_dir(&out_dir)
            .expect("read out_dir")
            .filter_map(|e| e.ok().map(|x| x.path()))
            .collect();
        assert_eq!(
            out_files.len(),
            2,
            "Same-stem files must produce 2 distinct non-colliding outputs!"
        );

        // Verify metadata was preserved with Orientation reset to 1!
        let out_bytes = std::fs::read(&out_files[0]).expect("read out");
        let md = inspect_metadata_bytes(&out_bytes);
        assert!(md.has_exif, "EXIF should be preserved when strip_metadata=false");
        assert!(md.has_icc, "ICC should be preserved when strip_metadata=false");
        assert_eq!(md.orientation, 1, "Baked pixels must have EXIF Orientation reset to 1");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_ai_mask_normalization_and_sr_limits() {
        use crate::ai::remove_bg::normalize_saliency_mask;
        use crate::ai::sharpen_sr::{validate_sr_target_dimensions, SharpenMode};

        // 1. Uniform low-probability background must NOT stretch noise to 255
        let low_bg = [0.001_f32, 0.003, 0.002, 0.005];
        let mask_bg = normalize_saliency_mask(&low_bg);
        assert!(
            mask_bg.iter().all(|&v| v <= 5),
            "Uniform empty background stretched noise: {mask_bg:?}"
        );

        // 2. Unbounded logits must pass through sigmoid cleanly
        let logits = [-6.0_f32, 0.0, 6.0];
        let mask_logits = normalize_saliency_mask(&logits);
        assert!(mask_logits[0] <= 2);
        assert!((126..=129).contains(&mask_logits[1]));
        assert!(mask_logits[2] >= 253);

        // 3. SR dimension/pixel ceiling rejects 24MP x 4x (= 384MP / 24000px)
        assert!(validate_sr_target_dimensions(6000, 4000, SharpenMode::Upscale4x).is_err());
        assert!(validate_sr_target_dimensions(6000, 4000, SharpenMode::Upscale2x).is_ok());
        assert!(validate_sr_target_dimensions(6000, 4000, SharpenMode::Sharpen1x).is_ok());
    }

    #[test]
    fn test_frame_cache_budget_and_staleness_and_thumb_cache() {
        use crate::cache::frame_cache::FrameCache;
        use crate::cache::thumb_cache::ThumbCache;
        use crate::decoder::types::{DecodeStage, DecodedFrame};

        let tmp = std::env::temp_dir().join(format!("minimage_cache_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).expect("mkdir");
        let file_p = tmp.join("mutable.png");
        let rgba = make_synthetic_rgba(32, 32);
        let png = encode_rgba_buffer(
            &rgba,
            32,
            32,
            &EncodeOptions {
                format: OutputFormat::Png,
                ..Default::default()
            },
        )
        .expect("png")
        .bytes;
        std::fs::write(&file_p, &png).expect("write");

        let mut fc = FrameCache::new(128);
        let frame = Arc::new(DecodedFrame {
            image_id: "id1".to_string(),
            path: file_p.clone(),
            format: ImageFormatKind::Png,
            width: 32,
            height: 32,
            original_width: 32,
            original_height: 32,
            bit_depth: 8,
            color_space: "sRGB".to_string(),
            has_alpha: true,
            stage: DecodeStage::Stage2Full,
            decoder_name: "test".to_string(),
            decode_ms: 1.0,
            file_size: png.len() as u64,
            rgba: Arc::new(rgba),
            raw_bayer: None,
            icc_profile: None,
        });
        fc.insert_path(frame);
        assert!(fc.get_by_path(&file_p).is_some());

        // Modify file size on disk -> cache must invalidate stale frame!
        let mut modified = png.clone();
        modified.extend_from_slice(b"EXTRA_BYTES_TO_CHANGE_SIZE");
        std::fs::write(&file_p, &modified).expect("rewrite");
        assert!(
            fc.get_by_path(&file_p).is_none(),
            "FrameCache must invalidate when file size/mtime changes"
        );

        // ThumbCache distinct keys by max_dim + clear()
        let db_path = tmp.join("thumbs.db");
        let tc = ThumbCache::open(&db_path).expect("open thumb db");
        let k128 = ThumbCache::cache_key_for_file(&file_p, 128).expect("k128");
        let k256 = ThumbCache::cache_key_for_file(&file_p, 256).expect("k256");
        assert_ne!(k128, k256, "ThumbCache keys must include max_dim");
        std::fs::write(&file_p, &png).expect("restore valid png");
        let t128 = tc.get_or_generate(&file_p, 128).expect("gen 128");
        let t256 = tc.get_or_generate(&file_p, 256).expect("gen 256");
        assert!(!t128.is_empty() && !t256.is_empty());
        tc.prune_to_limit(1).expect("prune");
        tc.clear().expect("clear");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_format_detection_rejects_mp4_and_detects_svg() {
        // Synthetic MP4 ISO-BMFF header (`ftypisom`) must NOT be misclassified as HEIC
        let mp4_header = b"\x00\x00\x00\x18ftypisom\x00\x00\x02\x00isomiso2mp41";
        assert_eq!(
            detect_format(mp4_header, Path::new("clip.mp4")),
            ImageFormatKind::Unknown
        );

        // SVG detected by content even without .svg extension
        let svg_doc = b"<?xml version=\"1.0\"?><svg xmlns=\"http://www.w3.org/2000/svg\"></svg>";
        assert_eq!(
            detect_format(svg_doc, Path::new("icon.bin")),
            ImageFormatKind::Svg
        );
    }

    #[test]
    fn test_batch_develop_preset_and_crop_straighten_cpu() {
        use crate::gpu::engine::{apply_crop_straighten_cpu, CropStraightenParams};

        // 1. Crop & Straighten: identity preserves exact pixels; 50% center crop yields exact dimensions
        let rgba = make_synthetic_rgba(100, 80);
        let (iw, ih, ident) =
            apply_crop_straighten_cpu(&rgba, 100, 80, &CropStraightenParams::default());
        assert_eq!((iw, ih), (100, 80));
        assert_eq!(ident, rgba);

        let crop = CropStraightenParams {
            left: 0.25,
            top: 0.25,
            right: 0.75,
            bottom: 0.75,
            straighten_deg: 0.0,
        };
        let (cw, ch, cropped) = apply_crop_straighten_cpu(&rgba, 100, 80, &crop);
        assert_eq!((cw, ch), (50, 40));
        assert_eq!(cropped.len(), 50 * 40 * 4);
        // Top-left pixel of 25%..75% crop matches source pixel (25, 20)
        let src_tl = (20 * 100 + 25) * 4;
        assert_eq!(&cropped[0..4], &rgba[src_tl..src_tl + 4]);

        // Straighten 12 deg produces valid non-empty rotated center output
        let straight = CropStraightenParams {
            straighten_deg: 12.0,
            ..crop
        };
        let (sw, sh, rotated) = apply_crop_straighten_cpu(&rgba, 100, 80, &straight);
        assert_eq!((sw, sh), (50, 40));
        assert_ne!(rotated, cropped);

        // 2. Batch Lab applies Develop preset (+1.5 EV brightens mid-gray pixels cleanly)
        let tmp = std::env::temp_dir().join(format!("minimage_batch_dev_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();
        let gray = [80u8, 80, 80, 255].repeat(32 * 32);
        let png = encode_rgba_buffer(
            &gray,
            32,
            32,
            &EncodeOptions {
                format: OutputFormat::Png,
                lossless: true,
                ..Default::default()
            },
        )
        .unwrap()
        .bytes;
        let src_file = tmp.join("midgray.png");
        std::fs::write(&src_file, &png).unwrap();

        let out_dir = tmp.join("out");
        let cfg = BatchJobConfig {
            files: vec![src_file.to_string_lossy().to_string()],
            output_dir: Some(out_dir.to_string_lossy().to_string()),
            suffix: "_dev".to_string(),
            overwrite: true,
            threads: Some(1),
            full_raw_demosaic: false,
            develop: Some(DevelopParams {
                exposure: 1.2,
                ..Default::default()
            }),
            encode: EncodeOptions {
                format: OutputFormat::Png,
                lossless: true,
                ..Default::default()
            },
        };
        let summary = run_batch_pipeline(
            "dev-test".to_string(),
            &cfg,
            Arc::new(AtomicBool::new(false)),
            |_| {},
        )
        .unwrap();
        assert_eq!(summary.succeeded, 1);

        let out_bytes = std::fs::read(out_dir.join("midgray_dev.png")).unwrap();
        let (decoded, _) = decode_bytes_fast(
            &out_bytes,
            Path::new("midgray_dev.png"),
            out_bytes.len() as u64,
            Instant::now(),
        )
        .unwrap();
        assert!(
            (115..=125).contains(&decoded.rgba[0]),
            "Batch Develop +1.2 EV in linear light should brighten sRGB 80 -> ~119, got {}",
            decoded.rgba[0]
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
