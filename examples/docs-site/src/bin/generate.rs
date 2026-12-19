//! `generate <out-dir> <wasm-bindgen module>`: writes the pages and text
//! assets of the site. `cargo xtask docs-site build` runs it.

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use surface_docs_site::{coverage, pages};

    let mut args = std::env::args().skip(1);
    let (Some(out), Some(script)) = (args.next(), args.next()) else {
        return Err("usage: generate <out-dir> <wasm-bindgen module>".into());
    };
    let coverage = coverage::Coverage::parse(coverage::JSON)?;
    let out = std::path::PathBuf::from(out);
    for (path, text) in pages::render(&coverage, &pages::Build { script: &script })? {
        let path = out.join(path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, text)?;
    }
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn main() {}
