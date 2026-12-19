//! menu: rules of `docs/material-web/menu.md`. No cases yet.
//!
//! - met: Container: surface-container, corner 4, level 2, padding 8 top and bottom
//! - planned: Width: as the longest item, 112 to 280, never wider than the window less 16
//! - met: Item: 48 high, side padding 12, gap 12, icon 24, Label Large; trailing text Label Medium
//! - planned: Long label: one line up to the maximum width; a short word is never split
//! - met: State layers: on-surface, hover 8%, focus 10%, pressed 10%
//! - planned: Focus with hover: ring 3 inside the item, layer at the focus opacity
//! - met: Disabled: on-surface 38%, no layer
//! - met: Right-to-left: the list opens from the start edge
//! - met: Forced colors: list edge CanvasText, disabled GrayText, focus ring visible

use crate::case::Family;

pub fn family() -> Family {
    Family::new("menu")
}
