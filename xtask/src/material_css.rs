//! Generate or verify `crates/surface-material-html/assets/css/{tokens,surface-material}.css`
//! and the small copies of the style sheet and the script.

use anyhow::{bail, Context, Result};
use std::fs;

use surface_material_html::css::{
    generate_combined_css_from_parts, generate_tokens_css, CSS_FILES,
};
use surface_material_html::small::small_css;

use crate::small_js::{check_size, small_js};
use crate::workspace::Workspace;

pub fn run(ws: &Workspace, args: Vec<String>) -> Result<()> {
    let mut check = false;
    for arg in args {
        match arg.as_str() {
            "--check" => check = true,
            other => bail!("unknown flag `{other}` for `material-css` (expected `--check`)"),
        }
    }

    let assets = ws
        .root
        .join("crates")
        .join("surface-material-html")
        .join("assets");
    let css_dir = assets.join("css");
    let js_dir = assets.join("js");

    let tokens_path = css_dir.join("tokens.css");
    let combined_path = css_dir.join("surface-material.css");

    let expected_tokens = generate_tokens_css();
    let mut disk_parts = Vec::with_capacity(CSS_FILES.len());
    disk_parts.push(expected_tokens.clone());
    for file in CSS_FILES.iter().skip(1) {
        disk_parts.push(read_part(&css_dir.join(file.name))?);
    }
    let part_refs: Vec<&str> = disk_parts.iter().map(String::as_str).collect();
    let expected_combined = generate_combined_css_from_parts(&part_refs);

    let expected_small_css = small_css(&expected_combined);
    let expected_small_js = small_js(&read_part(&js_dir.join("surface-elements.js"))?)
        .context("cannot make surface-elements.min.js")?;
    let small_js_len = expected_small_js.len();
    let files = [
        (tokens_path, expected_tokens),
        (combined_path, expected_combined),
        (css_dir.join("surface-material.min.css"), expected_small_css),
        (js_dir.join("surface-elements.min.js"), expected_small_js),
    ];

    if check {
        let mut stale = Vec::new();
        for (path, expected) in &files {
            check_file(path, expected, &mut stale)?;
        }
        if !stale.is_empty() {
            bail!(
                "Material CSS is out of date ({}). Run `cargo xtask material-css` to regenerate.",
                stale.join(", ")
            );
        }
        check_size(small_js_len)?;
        println!("material-css: up to date");
        return Ok(());
    }

    fs::create_dir_all(&css_dir)
        .with_context(|| format!("failed to create {}", css_dir.display()))?;
    for (path, expected) in &files {
        fs::write(path, expected).with_context(|| format!("failed to write {}", path.display()))?;
        println!("wrote {}", path.display());
    }
    // After the files, so that a person can look at a script that is too large.
    check_size(small_js_len)
}

fn read_part(path: &std::path::Path) -> Result<String> {
    fs::read_to_string(path).with_context(|| format!("failed to read {}", path.display()))
}

fn check_file(path: &std::path::Path, expected: &str, stale: &mut Vec<String>) -> Result<()> {
    let actual = fs::read_to_string(path).unwrap_or_default();
    if actual != expected {
        stale.push(path.display().to_string());
    }
    Ok(())
}
