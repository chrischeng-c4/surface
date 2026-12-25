//! A module with one banner, for `tests/size_640.rs`.

use std::hint::black_box;

use surface_material_html::{banner, BannerOptions, BannerSeverity, Plain};

#[no_mangle]
pub extern "C" fn probe() -> bool {
    let mut options: BannerOptions<'_, Plain> =
        BannerOptions::new(black_box("b"), "Saved").severity(BannerSeverity::Success);
    // The compiler does not know the severity after this.
    black_box(&mut options);
    black_box(banner(options)).is_some()
}
