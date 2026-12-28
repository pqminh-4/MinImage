use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use ed25519_dalek::{Signer, SigningKey};
use minimage_installer::sfx;
use serde_json::Value;

const MANIFEST_SIGNING_DOMAIN: &[u8] = b"MinImage-Update-Manifest-v1\n";

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.iter().any(|a| a == "--keygen") {
        run_keygen();
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--sign-manifest") {
        let Some(manifest_path) = args.get(pos + 1) else {
            eprintln!("Usage: minimage-packager --sign-manifest <latest.json>");
            std::process::exit(2);
        };
        if let Err(e) = sign_manifest_file(Path::new(manifest_path)) {
            eprintln!("minimage-packager --sign-manifest error: {e}");
            std::process::exit(1);
        }
        return;
    }

    let mut stub_path: Option<PathBuf> = None;
    let mut out_path: Option<PathBuf> = None;
    let mut files: Vec<PathBuf> = Vec::new();

    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--stub" => {
                if let Some(v) = args.get(i + 1) {
                    stub_path = Some(PathBuf::from(v));
                    i += 2;
                    continue;
                }
            }
            "--out" => {
                if let Some(v) = args.get(i + 1) {
                    out_path = Some(PathBuf::from(v));
                    i += 2;
                    continue;
                }
            }
            "--file" => {
                if let Some(v) = args.get(i + 1) {
                    files.push(PathBuf::from(v));
                    i += 2;
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }

    let Some(stub) = stub_path else {
        eprintln!(
            "Usage:\n  minimage-packager --stub <stub.exe> --out <setup.exe> --file <bin1> [--file <bin2>...]\n  minimage-packager --keygen\n  minimage-packager --sign-manifest <latest.json> (reads MINIMAGE_UPDATE_SIGNING_KEY env)"
        );
        std::process::exit(2);
    };
    let Some(out) = out_path else {
        eprintln!("Missing --out <setup.exe>");
        std::process::exit(2);
    };
    if files.is_empty() {
        eprintln!("At least one --file <path> is required");
        std::process::exit(2);
    }

    let started = Instant::now();
    match sfx::pack_installer(&stub, &files, &out) {
        Ok(report) => {
            let ratio = if report.raw_payload_bytes > 0 {
                (report.compressed_bytes as f64 / report.raw_payload_bytes as f64) * 100.0
            } else {
                0.0
            };
            println!(
                "Packed SFX installer in {:.2}s: {}",
                started.elapsed().as_secs_f64(),
                out.display()
            );
            println!(
                "  Stub: {:.2} MB | Raw payload: {:.2} MB -> XZ/LZMA2: {:.2} MB ({:.1}%) | Final: {:.2} MB",
                report.stub_bytes as f64 / 1_048_576.0,
                report.raw_payload_bytes as f64 / 1_048_576.0,
                report.compressed_bytes as f64 / 1_048_576.0,
                ratio,
                report.final_setup_bytes as f64 / 1_048_576.0,
            );
            println!("  Payload SHA-256: {}", report.payload_sha256_hex);
            println!("  Setup   SHA-256: {}", report.setup_sha256_hex);
        }
        Err(e) => {
            eprintln!("minimage-packager error: {e}");
            std::process::exit(1);
        }
    }
}

fn run_keygen() {
    let mut seed = [0u8; 32];
    if let Err(e) = getrandom::getrandom(&mut seed) {
        eprintln!("OS CSPRNG error: {e}");
        std::process::exit(1);
    }
    let sk = SigningKey::from_bytes(&seed);
    let pk = sk.verifying_key().to_bytes();
    println!("MINIMAGE_UPDATE_SIGNING_KEY={}", sfx::to_hex(&seed));
    println!("MINIMAGE_UPDATE_PUBKEY={}", sfx::to_hex(&pk));
}

fn decode_hex_32(hex: &str) -> Result<[u8; 32], String> {
    let clean = hex.trim();
    if clean.len() != 64 {
        return Err(format!(
            "Expected 64 hex chars for Ed25519 key, got {}",
            clean.len()
        ));
    }
    let mut out = [0u8; 32];
    let bytes = clean.as_bytes();
    let nibble = |b: u8| match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    };
    for i in 0..32 {
        let hi = nibble(bytes[i * 2]).ok_or("Invalid hex character in signing key")?;
        let lo = nibble(bytes[i * 2 + 1]).ok_or("Invalid hex character in signing key")?;
        out[i] = (hi << 4) | lo;
    }
    Ok(out)
}

/// Builds the exact canonical byte sequence verified by `minimage_core::updater::verify_manifest_signature`.
fn canonical_manifest_bytes_from_json(doc: &Value) -> Result<Vec<u8>, String> {
    let get_str = |obj: &Value, key: &str| -> String {
        obj.get(key)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    let win = doc
        .get("windowsX64")
        .ok_or("Manifest missing windowsX64 object")?;
    let size_bytes = win
        .get("sizeBytes")
        .and_then(Value::as_u64)
        .ok_or("Manifest missing windowsX64.sizeBytes integer")?;

    let mut buf = Vec::with_capacity(512);
    buf.extend_from_slice(MANIFEST_SIGNING_DOMAIN);
    let push_str = |b: &mut Vec<u8>, s: &str| {
        b.extend_from_slice(&(s.len() as u32).to_le_bytes());
        b.extend_from_slice(s.as_bytes());
    };

    push_str(&mut buf, get_str(doc, "version").trim());
    push_str(&mut buf, get_str(doc, "publishedAt").trim());
    push_str(&mut buf, get_str(doc, "minSupportedVersion").trim());
    push_str(&mut buf, &get_str(doc, "notesVi"));
    push_str(&mut buf, &get_str(doc, "notesEn"));
    push_str(&mut buf, get_str(doc, "releasePageUrl").trim());
    push_str(&mut buf, get_str(win, "url").trim());
    push_str(&mut buf, &get_str(win, "sha256").trim().to_ascii_lowercase());
    buf.extend_from_slice(&size_bytes.to_le_bytes());
    push_str(&mut buf, get_str(win, "fileName").trim());
    Ok(buf)
}

fn sign_manifest_file(path: &Path) -> Result<(), String> {
    let key_hex = std::env::var("MINIMAGE_UPDATE_SIGNING_KEY")
        .map_err(|_| "Missing MINIMAGE_UPDATE_SIGNING_KEY environment variable")?;
    let seed = decode_hex_32(&key_hex)?;
    let signing_key = SigningKey::from_bytes(&seed);

    let raw = fs::read_to_string(path)
        .map_err(|e| format!("Failed reading {}: {e}", path.display()))?;
    let mut doc: Value =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid JSON in {}: {e}", path.display()))?;

    let canonical = canonical_manifest_bytes_from_json(&doc)?;
    let sig = signing_key.sign(&canonical);
    let sig_hex = sfx::to_hex(&sig.to_bytes());

    let obj = doc
        .as_object_mut()
        .ok_or("Manifest JSON root must be an object")?;
    obj.insert("signatureEd25519".to_string(), Value::String(sig_hex));

    let formatted =
        serde_json::to_string_pretty(&doc).map_err(|e| format!("Failed serializing JSON: {e}"))?;
    fs::write(path, formatted).map_err(|e| format!("Failed writing {}: {e}", path.display()))?;
    println!(
        "Signed {} with Ed25519 (pubkey: {})",
        path.display(),
        sfx::to_hex(&signing_key.verifying_key().to_bytes())
    );
    Ok(())
}
