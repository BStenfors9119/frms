//! filecheck — enforces the PWA's file-type rules (spec §2–3, rule 6).
//!
//! Source may only be `.rs`, `.css`, `.html`; config/assets `.toml`, `.json`,
//! `.md`, `.svg`, `.png`, `.woff2`, plus `Containerfile`, the lock file and git
//! files. The one JavaScript exception is `public/service-worker.js` — no other
//! `.js`, and never TypeScript. The build (and CI) runs this; a violation exits
//! non-zero so the build fails.
//!
//! The finished app in `dist/` necessarily carries Trunk's generated wasm-bindgen
//! loader (`.js`) and the `.wasm` itself, so inside `dist/` those two generated
//! types are allowed — everything else is held to the same rules.
//!
//! Pure std, no dependencies, so it builds anywhere with no toolchain concerns.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Source and asset extensions allowed anywhere.
const ALLOWED_EXT: &[&str] = &[
    "rs", "css", "html", // source
    "toml", "json", "md", "svg", "png", "woff2", // config + assets
];
/// Filenames with no extension (or non-matching ones) that are allowed.
const ALLOWED_NAMES: &[&str] = &[
    "Containerfile",
    "Cargo.lock",
    ".gitignore",
    ".gitattributes",
];
/// Directories never descended into.
const SKIP_DIRS: &[&str] = &["target", ".git"];

fn main() -> ExitCode {
    // Check the project the binary is run from (pwa/), or an explicit path arg.
    let root = std::env::args().nth(1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));

    let mut violations = Vec::new();
    walk(&root, &root, &mut violations);

    if violations.is_empty() {
        println!("file-type check: OK");
        ExitCode::SUCCESS
    } else {
        eprintln!("file-type check: {} disallowed file(s):", violations.len());
        for v in &violations {
            eprintln!("  {}", v);
        }
        eprintln!("\nAllowed: {:?} + service-worker.js (plus wasm/js inside dist/).", ALLOWED_EXT);
        ExitCode::FAILURE
    }
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if !SKIP_DIRS.contains(&name.as_str()) {
                walk(root, &path, out);
            }
            continue;
        }
        if !allowed(root, &path, &name) {
            let shown = path.strip_prefix(root).unwrap_or(&path).display().to_string();
            out.push(shown);
        }
    }
}

/// Whether one file is allowed, given its path (for the `dist/` exception) and
/// name.
fn allowed(root: &Path, path: &Path, name: &str) -> bool {
    if ALLOWED_NAMES.contains(&name) {
        return true;
    }
    // The single JavaScript exception, wherever it lives.
    if name == "service-worker.js" {
        return true;
    }
    let in_dist = path.strip_prefix(root).map(|p| p.starts_with("dist")).unwrap_or(false);
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext) if ALLOWED_EXT.contains(&ext) => true,
        // Trunk's generated loader + the compiled module, dist only.
        Some("js") | Some("wasm") if in_dist => true,
        _ => false,
    }
}
