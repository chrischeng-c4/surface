//! A module with one date range picker, for `tests/size_640.rs`.

use std::hint::black_box;

use surface_material_html::{date_range_picker, DateRangePickerOptions, Plain};

#[no_mangle]
pub extern "C" fn probe() -> bool {
    let mut options: DateRangePickerOptions<'_, Plain> =
        DateRangePickerOptions::new(black_box("r"), "from", "to", "Days").confirm(true);
    // The compiler does not know the options after this.
    black_box(&mut options);
    black_box(date_range_picker(options)).is_some()
}
