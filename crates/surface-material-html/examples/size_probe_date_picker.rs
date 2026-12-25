//! A module with one date picker, for `tests/size_640.rs`.

use std::hint::black_box;

use surface_material_html::{date_picker, DatePickerOptions, Plain};

#[no_mangle]
pub extern "C" fn probe() -> bool {
    let mut options: DatePickerOptions<'_, Plain> =
        DatePickerOptions::new(black_box("d"), "d", "Day").confirm(true);
    // The compiler does not know the options after this.
    black_box(&mut options);
    black_box(date_picker(options)).is_some()
}
