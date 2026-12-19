//! progress: rules of `docs/material-web/progress.md`. No cases yet.
//!
//! - planned: Linear determinate: 4 high, round ends, value primary on secondary-container (pixels)
//! - planned: Right-to-left: determinate fills from the right; the indeterminate bar stays in the track (motion mode)
//! - planned: Forced colors: the value in Highlight inside a CanvasText edge

use crate::case::Family;

pub fn family() -> Family {
    Family::new("progress")
}
