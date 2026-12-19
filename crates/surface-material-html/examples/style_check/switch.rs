//! switch: rules of `docs/material-web/selection.md`. No cases yet.
//!
//! - met: Track 52 x 32, outline 2; handle 16 off, 24 on or with icon
//! - planned: Pressed handle 28, from either side; reduced motion: no transition
//! - planned: State layer: 40 round, centered on the handle; primary on, on-surface off; hover 8%, focus 10%, pressed 10%; none when disabled
//! - planned: Handle on hover, focus, pressed: off on-surface-variant, on primary-container
//! - met: Rest colors: off track surface-container-highest, outline and handle outline; on track primary, handle on-primary
//! - met: Disabled colors, off and on
//! - planned: Focus with hover: the focus ring stays and the layer uses the focus opacity
//! - planned: Right-to-left: the handle (met) and its layer (planned) travel the other way
//! - planned: Forced colors: off edge and handle ButtonText; on Highlight; disabled edge, handle and label GrayText
//! - met: Long label: wraps beside the control, which keeps 52 x 32
//! - met: Hit area: control and label both toggle; 48 min on touch

use crate::case::Family;

pub fn family() -> Family {
    Family::new("switch")
}
