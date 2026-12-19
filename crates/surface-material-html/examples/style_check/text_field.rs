//! text-field: rules of `docs/material-web/text-field.md`. No cases yet.
//!
//! - met: Face: 56 min, corner 4, side padding 16
//! - planned: Outline and floating label: the outline opens behind the label, notch padding 4; no line crosses the text
//! - met: Border width: 1 at rest, 3 on focus
//! - planned: Focus with hover: a focused field keeps the focus colors under the pointer
//! - planned: Text start with a leading icon: value, label, prefix and placeholder start at 52
//! - planned: Prefix and suffix: hidden from sight while the label rests
//! - planned: Trailing icon, invalid: error; on hover without focus on-error-container
//! - met: Trailing icon, disabled: on-surface 38%
//! - met: Label and value type: Body Large; floating label Body Small
//! - planned: Long label: one line with an ellipsis; the notch is never wider than the face less 24
//! - met: Right-to-left: icons, affixes, label and notch mirror
//! - planned: Forced colors: face edge 1, focus 3 in CanvasText, disabled GrayText; the notch stays open
//! - planned: Hit area: the whole face places the caret; 48 min on touch

use crate::case::Family;

pub fn family() -> Family {
    Family::new("text-field")
}
