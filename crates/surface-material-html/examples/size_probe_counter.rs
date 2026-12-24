//! A module with a text field and a counter, for `tests/size_619.rs`.

#[path = "size_probe/field.rs"]
mod field;

#[no_mangle]
pub extern "C" fn probe() -> bool {
    field::build(|options| options.counter(std::hint::black_box(3)))
}
