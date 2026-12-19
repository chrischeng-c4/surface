//! extended-fab: rules of `docs/material-web/actions-extended.md`. No cases yet.
//!
//! - planned: Medium: 80 high, corner 20, icon 28, side space 26, gap 12, Title Large
//! - planned: Large: 96 high, corner 28, icon 36, side space 28, gap 16, Headline Small
//! - planned: Density: medium not under 68, large not under 84
//! - planned: Collapsed: a square of the size's height with the size's icon
//! - planned: Long label: wraps inside the face and the face grows

use crate::case::Family;

pub fn family() -> Family {
    Family::new("extended-fab")
}
