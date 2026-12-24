//! One text field, as a page builds it. `tests/size_619.rs` reads the module.

use std::hint::black_box;

use surface_material_html::{text_field, Plain, TextFieldOptions};

/// Builds the field after `change`. The `black_box` hides the options from the
/// compiler, as options that come from another part of an application do.
pub fn build(change: fn(TextFieldOptions<'_, Plain>) -> TextFieldOptions<'_, Plain>) -> bool {
    let mut options = change(TextFieldOptions::new(black_box("t"), "t", "Name"));
    black_box(&mut options);
    black_box(text_field(options)).is_some()
}
