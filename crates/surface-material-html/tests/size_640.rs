//! A WebAssembly file holds only the Material icons that the application and
//! its components name (issue 640).
//!
//! The test builds small modules and looks for the path data of all symbols in
//! their bytes. The module that looks a symbol up by name shows that each path
//! can be found.

#![cfg(not(target_arch = "wasm32"))]

#[path = "wasm/module.rs"]
mod wasm;

use surface_material_tokens::MaterialSymbol;

fn module(example: &str) -> Vec<u8> {
    wasm::module("size_640", example)
}

/// Every path of every symbol, with the name of its symbol and of its form.
fn paths() -> Vec<(String, &'static str)> {
    let mut paths = Vec::new();
    for symbol in MaterialSymbol::ALL {
        paths.push((
            format!("{} outlined", symbol.name()),
            symbol.outlined_path(),
        ));
        if let Some(filled) = symbol.filled_path() {
            paths.push((format!("{} filled", symbol.name()), filled));
        }
    }
    paths
}

/// The paths that `module` holds, without a path that is only a part of one of
/// the `expected` ones.
fn held(module: &[u8], expected: &[&str]) -> Vec<String> {
    let parts: Vec<&str> = paths()
        .iter()
        .filter(|(label, _)| expected.contains(&label.as_str()))
        .map(|(_, path)| *path)
        .collect();
    assert_eq!(
        parts.len(),
        expected.len(),
        "an expected path has no symbol"
    );
    paths()
        .into_iter()
        .filter(|(label, path)| {
            wasm::has(module, path.as_bytes())
                && (expected.contains(&label.as_str())
                    || !parts.iter().any(|part| part.contains(path)))
        })
        .map(|(label, _)| label)
        .collect()
}

#[test]
fn a_look_up_by_name_brings_every_path() {
    let list = module("size_probe_icon_list");
    let missing: Vec<String> = paths()
        .into_iter()
        .filter(|(_, path)| !wasm::has(&list, path.as_bytes()))
        .map(|(label, _)| label)
        .collect();
    assert_eq!(missing, [""; 0], "not found in the module with the list");
}

#[test]
fn one_button_with_one_icon_brings_one_path() {
    let expected = ["add outlined"];
    assert_eq!(held(&module("size_probe_icon"), &expected), expected);
}

/// A banner picks its icon when the program runs, so it brings the four of its
/// severities. It draws them outlined only.
#[test]
fn a_banner_brings_the_outlined_paths_of_its_four_icons() {
    let expected = [
        "check_circle outlined",
        "error outlined",
        "info outlined",
        "warning outlined",
    ];
    assert_eq!(held(&module("size_probe_banner"), &expected), expected);
}

/// A date picker draws each of its icons outlined.
#[test]
fn a_date_picker_brings_outlined_paths_only() {
    let expected = [
        "arrow_drop_down outlined",
        "calendar_today outlined",
        "chevron_left outlined",
        "chevron_right outlined",
        "edit outlined",
    ];
    assert_eq!(held(&module("size_probe_date_picker"), &expected), expected);
}
