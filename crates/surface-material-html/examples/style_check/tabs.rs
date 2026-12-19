//! tabs: rules of `docs/material-web/tabs.md`. No cases yet.
//!
//! - met: Height: 48, or 64 with icon and label
//! - planned: Primary indicator: content width less 2 on each side, at least 24; 3 high, top corners 3
//! - met: Secondary indicator: the full tab width, 2 high
//! - planned: Divider: 1 in outline-variant
//! - planned: Colors: active primary; inactive on-surface-variant, on-surface under hover, focus or press
//! - planned: State layers: hover 8%, focus 10%, pressed 10%
//! - planned: Focus with hover: ring 3 inside the tab, layer at the focus opacity
//! - met: Disabled: on-surface 38%, no layer
//! - met: Long labels: one line; the row scrolls, the page does not at 390
//! - met: Right-to-left: order and arrow keys mirror
//! - planned: Forced colors: indicator Highlight, divider CanvasText, disabled GrayText

use crate::case::Family;

pub fn family() -> Family {
    Family::new("tabs")
}
