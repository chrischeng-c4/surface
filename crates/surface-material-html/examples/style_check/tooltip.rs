//! tooltip: rules of `docs/material-web/containment-extended.md`. No cases yet.
//!
//! - planned: Width: as the text, 40 to 320, never wider than the window less 32
//! - planned: Long text: wraps inside the box; long words break
//! - met: Box: inverse-surface, inverse-on-surface, corner 4, padding 8 and 4, 24 min

use crate::case::Family;

pub fn family() -> Family {
    Family::new("tooltip")
}
