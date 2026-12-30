//! Sets `COMPANION_VERSION`: the version, followed by the commit unless it is tagged.

use std::{env, path::Path, process::Command};

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    output.status.success().then(|| text.trim().into())
}

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    // Cargo runs this again each time if a file is missing.
    for name in ["HEAD", "logs/HEAD", "refs/tags", "packed-refs"] {
        if let Some(path) = git(&["rev-parse", "--git-path", name])
            && Path::new(&path).exists()
        {
            println!("cargo::rerun-if-changed={path}");
        }
    }
    let mut version = env::var("CARGO_PKG_VERSION").expect("set by Cargo");
    // Sources without their repository may sit inside another one.
    let ours = git(&["ls-files", "--error-unmatch", "Cargo.toml"]).is_some();
    if ours
        && git(&["describe", "--exact-match", "--tags"]).is_none()
        && let Some(commit) = git(&["rev-parse", "--short", "HEAD"])
    {
        version = format!("{version}+{commit}");
    }
    println!("cargo::rustc-env=COMPANION_VERSION={version}");
}
