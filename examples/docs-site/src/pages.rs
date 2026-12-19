//! The HTML pages and the text assets of the site.

use std::collections::BTreeMap;

use crate::coverage::Coverage;

/// URL of the wasm-bindgen module, relative to the site root.
pub struct Build<'a> {
    pub script: &'a str,
}

/// Every file that the generator writes, by path relative to the site root.
pub fn render(
    _coverage: &Coverage,
    _build: &Build<'_>,
) -> Result<BTreeMap<String, String>, String> {
    Ok(BTreeMap::new())
}
