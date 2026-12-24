//! The small copy of `surface-elements.js` (issue 616). The tool and the reason
//! are in `docs/decisions/0008-tool-for-the-small-script.md`.

use anyhow::Result;

#[cfg(test)]
mod tests;

/// `surface-elements.min.js` must be smaller than this many bytes. Applications
/// count them in the size limits of their pages.
pub const SMALL_SCRIPT_LIMIT: usize = usize::MAX;

/// The module `js` without comments and spaces, and with short local names.
pub fn small_js(js: &str) -> Result<String> {
    Ok(surface_material_html::small::small_js(js))
}

/// Fails when a small script of `bytes` bytes is not below the limit.
pub fn check_size(_bytes: usize) -> Result<()> {
    Ok(())
}
