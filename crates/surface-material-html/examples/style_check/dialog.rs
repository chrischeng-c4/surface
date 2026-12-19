//! dialog: rules of `docs/material-web/dialog.md`. No cases yet.
//!
//! - met: Container: surface-container-high, corner 28, width 280 to 560, padding 24
//! - met: Type and color: headline, text, icon and actions
//! - planned: Modal when the server renders it open (with and without the script); no close event on upgrade
//! - planned: Scrolling: only the supporting text and body scroll
//! - planned: Long text: a long word breaks, no sideways scroll, actions wrap
//! - met: Right-to-left: header, text and action order mirror
//! - planned: Forced colors: edge 2 in CanvasText, no shadow
//! - planned: Exit motion: surface and backdrop fade out; none under reduced motion (motion mode)
//! - met: Narrow window: 16 from each side at 390 wide

use crate::case::Family;

pub fn family() -> Family {
    Family::new("dialog")
}
