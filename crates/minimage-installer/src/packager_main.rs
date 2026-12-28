use minimage_installer::sfx;

use std::path::PathBuf;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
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
        eprintln!("Usage: minimage-packager --stub <stub.exe> --out <setup.exe> --file <bin1> [--file <bin2>...]");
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
