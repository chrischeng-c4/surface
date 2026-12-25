//! A module with one button with one icon, for `tests/size_640.rs`.

use std::hint::black_box;

use surface_material_html::{button, ButtonAction, ButtonOptions, Plain};
use surface_material_tokens::MaterialSymbol;

#[no_mangle]
pub extern "C" fn probe() -> bool {
    let mut options: ButtonOptions<'_, Plain> =
        ButtonOptions::new(black_box("b"), "Add", ButtonAction::Script)
            .leading_icon(MaterialSymbol::Add);
    // As options that come from another part of an application do.
    black_box(&mut options);
    black_box(button(options)).is_some()
}
