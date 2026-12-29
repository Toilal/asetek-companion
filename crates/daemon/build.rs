//! Windows needs a manifest to load the common controls used by the tray menu.

fn main() -> std::io::Result<()> {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        embed_manifest::embed_manifest(embed_manifest::new_manifest("asetek-companiond"))?;
    }
    println!("cargo:rerun-if-changed=build.rs");
    Ok(())
}
