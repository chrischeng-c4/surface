//! A module with one button whose icon is picked by name from all symbols, for
//! `tests/size_640.rs`.

use std::hint::black_box;

use surface_material_html::{button, ButtonAction, ButtonOptions, Plain};
use surface_material_tokens::MaterialSymbol;

#[no_mangle]
pub extern "C" fn probe() -> bool {
    let Some(symbol) = MaterialSymbol::from_name(black_box("add")) else {
        return false;
    };
    let mut options: ButtonOptions<'_, Plain> =
        ButtonOptions::new(black_box("b"), "Add", ButtonAction::Script).leading_icon(symbol);
    black_box(&mut options);
    black_box(button(options)).is_some()
}
