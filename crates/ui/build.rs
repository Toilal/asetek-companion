use std::{env, fs, io, path::Path, process::Command, time::SystemTime};

/// What the page is made of. Not `dist`, which is written here.
const SOURCES: [&str; 5] = [
    "web",
    "package.json",
    "package-lock.json",
    "tsconfig.json",
    "vite.config.ts",
];

fn main() {
    for source in SOURCES {
        println!("cargo::rerun-if-changed={source}");
    }
    // `npm run dev` serves the page itself.
    println!("cargo::rerun-if-env-changed=TAURI_CONFIG");
    if !env::var("TAURI_CONFIG").is_ok_and(|config| config.contains("devUrl")) {
        build_page();
    }
    tauri_build::build()
}

fn build_page() {
    let modified = |path: &str| fs::metadata(path).and_then(|m| m.modified()).ok();
    let installed: Option<SystemTime> = modified("node_modules/.package-lock.json");
    if installed.is_none() || installed < modified("package-lock.json") {
        npm(&["ci"]);
    }
    npm(&["run", "build"]);
    assert!(Path::new("dist/index.html").exists(), "npm built no page");
}

fn npm(args: &[&str]) {
    let program = if cfg!(windows) { "npm.cmd" } else { "npm" };
    // Cargo reads the standard output of this program.
    let status = Command::new(program)
        .args(args)
        .stdout(io::stderr())
        .status()
        .unwrap_or_else(|e| panic!("cannot run npm, is Node.js installed? {e}"));
    assert!(status.success(), "npm {} failed", args.join(" "));
}
