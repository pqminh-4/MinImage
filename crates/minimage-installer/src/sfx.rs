#![allow(dead_code)]

use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};

use lzma_rust2::{XzOptions, XzReader, XzWriterMt};
use sha2::{Digest, Sha256};

pub const SFX_MAGIC: [u8; 16] = *b"MINIMG_SFX_V1\0\0\0";
pub const FOOTER_LEN: u64 = 64; // 16 magic + 8 offset + 8 len + 32 sha256

#[derive(Debug, Clone)]
pub struct SfxFooter {
    pub payload_offset: u64,
    pub payload_len: u64,
    pub payload_sha256: [u8; 32],
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct PackReport {
    pub stub_bytes: u64,
    pub raw_payload_bytes: u64,
    pub compressed_bytes: u64,
    pub final_setup_bytes: u64,
    pub payload_sha256_hex: String,
    pub setup_sha256_hex: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct ExtractReport {
    pub extracted_files: Vec<PathBuf>,
    pub total_uncompressed_bytes: u64,
    pub uninstall_stub_bytes: u64,
}

/// Checks whether a filename inside the SFX archive is a plain basename with zero path traversal.
pub fn validate_archive_entry_name(name: &str) -> Result<&str, String> {
    if name.is_empty()
        || name.contains('/')
        || name.contains('\\')
        || name.contains("..")
        || name.contains(':')
        || name.contains('\0')
    {
        return Err(format!("Unsafe archive entry name: '{name}'"));
    }
    Ok(name)
}

/// Packs `[stub][XZ-LZMA2 solid payload][64-byte footer]` into a single self-extracting `.exe`.
pub fn pack_installer(
    stub_path: &Path,
    files: &[PathBuf],
    out_path: &Path,
) -> Result<PackReport, String> {
    if files.is_empty() {
        return Err("No payload files specified for packaging".to_string());
    }
    let stub_bytes =
        fs::read(stub_path).map_err(|e| format!("Failed reading stub {}: {e}", stub_path.display()))?;
    let payload_offset = stub_bytes.len() as u64;

    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed creating output dir: {e}"))?;
    }

    // Build solid uncompressed stream into multi-threaded XZ/LZMA2 compressor
    let workers = std::thread::available_parallelism()
        .map(|n| n.get().clamp(2, 16) as u32)
        .unwrap_or(4);
    let mut opts = XzOptions::with_preset(6);
    opts.block_size = NonZeroU64::new(12 * 1024 * 1024);

    let mut compressed_buf: Vec<u8> = Vec::with_capacity(24 * 1024 * 1024);
    let mut raw_total: u64 = 0;

    {
        let mut xz = XzWriterMt::new(&mut compressed_buf, opts, workers)
            .map_err(|e| format!("Failed initializing XZ/LZMA2 encoder: {e}"))?;

        let count = files.len() as u32;
        xz.write_all(&count.to_le_bytes())
            .map_err(|e| format!("Archive header write error: {e}"))?;

        let mut io_buf = vec![0u8; 256 * 1024];
        for file_path in files {
            let name = file_path
                .file_name()
                .and_then(|s| s.to_str())
                .ok_or_else(|| format!("Invalid payload file path: {}", file_path.display()))?;
            validate_archive_entry_name(name)?;

            let meta = fs::metadata(file_path)
                .map_err(|e| format!("Failed stat {}: {e}", file_path.display()))?;
            let raw_len = meta.len();
            raw_total = raw_total.saturating_add(raw_len);

            let name_bytes = name.as_bytes();
            let name_len = u16::try_from(name_bytes.len())
                .map_err(|_| format!("File name too long: {name}"))?;
            xz.write_all(&name_len.to_le_bytes())
                .map_err(|e| e.to_string())?;
            xz.write_all(name_bytes).map_err(|e| e.to_string())?;
            xz.write_all(&raw_len.to_le_bytes())
                .map_err(|e| e.to_string())?;

            let mut f = File::open(file_path)
                .map_err(|e| format!("Failed opening {}: {e}", file_path.display()))?;
            let mut copied: u64 = 0;
            loop {
                let n = f.read(&mut io_buf).map_err(|e| e.to_string())?;
                if n == 0 {
                    break;
                }
                xz.write_all(&io_buf[..n]).map_err(|e| e.to_string())?;
                copied += n as u64;
            }
            if copied != raw_len {
                return Err(format!("File size changed during packing: {name}"));
            }
        }

        xz.finish()
            .map_err(|e| format!("Failed finalizing XZ/LZMA2 stream: {e}"))?;
    }

    let payload_len = compressed_buf.len() as u64;
    let payload_sha: [u8; 32] = Sha256::digest(&compressed_buf).into();

    // Build 64-byte footer
    let mut footer = [0u8; 64];
    footer[0..16].copy_from_slice(&SFX_MAGIC);
    footer[16..24].copy_from_slice(&payload_offset.to_le_bytes());
    footer[24..32].copy_from_slice(&payload_len.to_le_bytes());
    footer[32..64].copy_from_slice(&payload_sha);

    // Write final single-file setup executable while computing full-file SHA-256
    let mut setup_hasher = Sha256::new();
    let out_file = File::create(out_path)
        .map_err(|e| format!("Failed creating {}: {e}", out_path.display()))?;
    let mut w = BufWriter::with_capacity(512 * 1024, out_file);
    w.write_all(&stub_bytes).map_err(|e| e.to_string())?;
    setup_hasher.update(&stub_bytes);
    w.write_all(&compressed_buf).map_err(|e| e.to_string())?;
    setup_hasher.update(&compressed_buf);
    w.write_all(&footer).map_err(|e| e.to_string())?;
    setup_hasher.update(&footer);
    w.flush().map_err(|e| e.to_string())?;

    let final_setup_bytes = payload_offset + payload_len + FOOTER_LEN;
    let setup_sha: [u8; 32] = setup_hasher.finalize().into();

    Ok(PackReport {
        stub_bytes: payload_offset,
        raw_payload_bytes: raw_total,
        compressed_bytes: payload_len,
        final_setup_bytes,
        payload_sha256_hex: to_hex(&payload_sha),
        setup_sha256_hex: to_hex(&setup_sha),
    })
}

/// Reads and structurally validates the 64-byte SFX footer at the end of `exe_path`.
pub fn read_sfx_footer(exe_path: &Path) -> Result<SfxFooter, String> {
    let mut f =
        File::open(exe_path).map_err(|e| format!("Failed opening installer executable: {e}"))?;
    let file_len = f
        .metadata()
        .map_err(|e| format!("Failed reading installer metadata: {e}"))?
        .len();
    if file_len < FOOTER_LEN {
        return Err("Installer executable does not contain an SFX payload".to_string());
    }

    f.seek(SeekFrom::End(-(FOOTER_LEN as i64)))
        .map_err(|e| format!("Footer seek failed: {e}"))?;
    let mut buf = [0u8; 64];
    f.read_exact(&mut buf)
        .map_err(|e| format!("Footer read failed: {e}"))?;

    if buf[0..16] != SFX_MAGIC {
        return Err("Missing MINIMG_SFX_V1 payload footer (running standalone stub?)".to_string());
    }

    let payload_offset = u64::from_le_bytes(buf[16..24].try_into().unwrap());
    let payload_len = u64::from_le_bytes(buf[24..32].try_into().unwrap());
    let mut payload_sha256 = [0u8; 32];
    payload_sha256.copy_from_slice(&buf[32..64]);

    let expected_end = payload_offset
        .checked_add(payload_len)
        .and_then(|v| v.checked_add(FOOTER_LEN))
        .ok_or_else(|| "SFX footer offsets overflow".to_string())?;
    if payload_offset == 0 || payload_len == 0 || expected_end != file_len {
        return Err(format!(
            "Corrupted SFX footer offsets (offset={payload_offset}, len={payload_len}, total={file_len})"
        ));
    }

    Ok(SfxFooter {
        payload_offset,
        payload_len,
        payload_sha256,
    })
}

/// Verifies payload SHA-256, extracts all files to `dest_dir` with progress callbacks (0.0..=1.0),
/// and copies ONLY the clean ~4 MB stub (`0..payload_offset`) to `dest_dir\Uninstall.exe`.
pub fn extract_sfx_payload<F>(
    exe_path: &Path,
    dest_dir: &Path,
    mut on_progress: F,
) -> Result<ExtractReport, String>
where
    F: FnMut(f32, String),
{
    let footer = read_sfx_footer(exe_path)?;
    fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Failed creating install directory {}: {e}", dest_dir.display()))?;

    // 1. Verify SHA-256 of the entire compressed payload BEFORE writing a single target file!
    on_progress(0.05, "verify".to_string());
    {
        let mut f = File::open(exe_path).map_err(|e| e.to_string())?;
        f.seek(SeekFrom::Start(footer.payload_offset))
            .map_err(|e| e.to_string())?;
        let mut reader = f.take(footer.payload_len);
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        let actual: [u8; 32] = hasher.finalize().into();
        if actual != footer.payload_sha256 {
            return Err(format!(
                "Installer payload SHA-256 verification failed (expected {}, got {})",
                to_hex(&footer.payload_sha256),
                to_hex(&actual)
            ));
        }
    }

    // 2. Stream-decompress XZ/LZMA2 payload directly to dest_dir
    on_progress(0.15, "extract".to_string());
    let mut f = File::open(exe_path).map_err(|e| e.to_string())?;
    f.seek(SeekFrom::Start(footer.payload_offset))
        .map_err(|e| e.to_string())?;
    let bounded = BufReader::with_capacity(256 * 1024, f.take(footer.payload_len));
    let mut xz = XzReader::new(bounded, true);

    let mut u32_buf = [0u8; 4];
    xz.read_exact(&mut u32_buf)
        .map_err(|e| format!("Failed reading archive file count: {e}"))?;
    let entry_count = u32::from_le_bytes(u32_buf);
    if entry_count == 0 || entry_count > 64 {
        return Err(format!("Unexpected archive entry count: {entry_count}"));
    }

    let mut extracted_files = Vec::with_capacity(entry_count as usize);
    let mut total_uncompressed: u64 = 0;
    let mut copy_buf = vec![0u8; 256 * 1024];

    for idx in 0..entry_count {
        let mut u16_buf = [0u8; 2];
        xz.read_exact(&mut u16_buf)
            .map_err(|e| format!("Failed reading entry {idx} name len: {e}"))?;
        let name_len = u16::from_le_bytes(u16_buf) as usize;
        let mut name_bytes = vec![0u8; name_len];
        xz.read_exact(&mut name_bytes)
            .map_err(|e| format!("Failed reading entry {idx} name: {e}"))?;
        let name = String::from_utf8(name_bytes)
            .map_err(|_| format!("Entry {idx} name is not valid UTF-8"))?;
        validate_archive_entry_name(&name)?;

        let mut u64_buf = [0u8; 8];
        xz.read_exact(&mut u64_buf)
            .map_err(|e| format!("Failed reading entry {idx} size: {e}"))?;
        let file_len = u64::from_le_bytes(u64_buf);

        let target_path = dest_dir.join(&name);
        let out_f = File::create(&target_path).map_err(|e| {
            format!(
                "Failed writing {} (is MinImage still running?): {e}",
                target_path.display()
            )
        })?;
        let mut w = BufWriter::with_capacity(256 * 1024, out_f);

        let mut remaining = file_len;
        let base_p = 0.15 + (idx as f32 / entry_count as f32) * 0.68;
        let span_p = 0.68 / entry_count as f32;
        let mut last_reported = 0u64;

        while remaining > 0 {
            let chunk = remaining.min(copy_buf.len() as u64) as usize;
            let n = xz
                .read(&mut copy_buf[..chunk])
                .map_err(|e| format!("Decompression error on {name}: {e}"))?;
            if n == 0 {
                return Err(format!("Unexpected EOF while extracting {name}"));
            }
            w.write_all(&copy_buf[..n])
                .map_err(|e| format!("Disk write error on {name}: {e}"))?;
            remaining -= n as u64;
            let done = file_len - remaining;
            if done.saturating_sub(last_reported) >= 1024 * 1024 || remaining == 0 {
                last_reported = done;
                let frac = if file_len > 0 {
                    done as f32 / file_len as f32
                } else {
                    1.0
                };
                on_progress(base_p + frac * span_p, format!("file:{name}"));
            }
        }
        w.flush().map_err(|e| e.to_string())?;
        total_uncompressed = total_uncompressed.saturating_add(file_len);
        extracted_files.push(target_path);
    }

    // 3. Copy ONLY the clean ~4 MB stub (`0..footer.payload_offset`) to `Uninstall.exe`!
    on_progress(0.86, "uninstaller".to_string());
    let uninstall_path = dest_dir.join("Uninstall.exe");
    let uninstall_stub_bytes = write_clean_uninstaller_stub(exe_path, &uninstall_path, footer.payload_offset)?;

    Ok(ExtractReport {
        extracted_files,
        total_uncompressed_bytes: total_uncompressed,
        uninstall_stub_bytes,
    })
}

fn write_clean_uninstaller_stub(
    setup_exe: &Path,
    uninstall_exe: &Path,
    stub_len: u64,
) -> Result<u64, String> {
    let src = File::open(setup_exe)
        .map_err(|e| format!("Failed opening setup exe to create Uninstall.exe: {e}"))?;
    let dst = File::create(uninstall_exe)
        .map_err(|e| format!("Failed creating {}: {e}", uninstall_exe.display()))?;
    let mut w = BufWriter::with_capacity(256 * 1024, dst);
    let copied = io::copy(&mut src.take(stub_len), &mut w)
        .map_err(|e| format!("Failed copying Uninstall.exe stub: {e}"))?;
    w.flush().map_err(|e| e.to_string())?;
    if copied != stub_len {
        return Err("Incomplete Uninstall.exe stub copy".to_string());
    }
    Ok(copied)
}

pub fn to_hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sfx_pack_extract_roundtrip_and_stub_split() {
        let tmp = std::env::temp_dir().join(format!(
            "minimage_sfx_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&tmp).unwrap();

        let stub_path = tmp.join("stub.exe");
        let stub_data = vec![0x4Du8; 8192]; // 8 KB mock stub
        fs::write(&stub_path, &stub_data).unwrap();

        let f1 = tmp.join("minimage.exe");
        let f2 = tmp.join("DirectML.dll");
        let f1_data: Vec<u8> = (0..65536).map(|i| ((i * 31) & 0xFF) as u8).collect();
        let f2_data: Vec<u8> = (0..32768).map(|i| ((i * 17 + 7) & 0xFF) as u8).collect();
        fs::write(&f1, &f1_data).unwrap();
        fs::write(&f2, &f2_data).unwrap();

        let setup_path = tmp.join("MinImage_test_setup.exe");
        let report = pack_installer(&stub_path, &[f1, f2], &setup_path).unwrap();
        assert_eq!(report.stub_bytes, 8192);
        assert_eq!(report.raw_payload_bytes, (65536 + 32768) as u64);
        assert!(report.final_setup_bytes > report.stub_bytes + FOOTER_LEN);

        let dest = tmp.join("installed");
        let mut saw_progress = false;
        let ext = extract_sfx_payload(&setup_path, &dest, |p, _| {
            if p >= 0.85 {
                saw_progress = true;
            }
        })
        .unwrap();

        assert!(saw_progress);
        assert_eq!(ext.extracted_files.len(), 2);
        assert_eq!(fs::read(dest.join("minimage.exe")).unwrap(), f1_data);
        assert_eq!(fs::read(dest.join("DirectML.dll")).unwrap(), f2_data);

        // Verify Uninstall.exe is EXACTLY the clean stub with ZERO payload attached!
        let uninst = fs::read(dest.join("Uninstall.exe")).unwrap();
        assert_eq!(uninst, stub_data);
        assert!(read_sfx_footer(&dest.join("Uninstall.exe")).is_err());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_sfx_detects_corrupted_payload_sha256() {
        let tmp = std::env::temp_dir().join(format!(
            "minimage_sfx_corrupt_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&tmp).unwrap();

        let stub = tmp.join("stub.exe");
        let bin = tmp.join("minimage.exe");
        fs::write(&stub, b"MOCK_STUB_BINARY_BYTES").unwrap();
        fs::write(&bin, vec![0xABu8; 4096]).unwrap();

        let setup = tmp.join("setup.exe");
        let report = pack_installer(&stub, &[bin], &setup).unwrap();

        // Flip 1 single bit inside compressed payload
        let mut bytes = fs::read(&setup).unwrap();
        let corrupt_idx = (report.stub_bytes + 4) as usize;
        bytes[corrupt_idx] ^= 0x01;
        fs::write(&setup, &bytes).unwrap();

        let dest = tmp.join("out");
        let res = extract_sfx_payload(&setup, &dest, |_, _| {});
        assert!(res.is_err());
        assert!(!dest.join("minimage.exe").exists());

        let _ = fs::remove_dir_all(&tmp);
    }
}
