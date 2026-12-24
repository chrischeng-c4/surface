//! A page with a text field and no counter has no code that only the counter
//! needs (issue 619).
//!
//! The test builds two small WebAssembly modules and reads their bytes. The one
//! with a counter shows that each mark below can be found.

#![cfg(not(target_arch = "wasm32"))]

use std::path::Path;
use std::process::Command;

fn module(example: &str) -> Vec<u8> {
    // A directory of its own, so this build does not wait for the outer one.
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("size_619");
    let output = Command::new(env!("CARGO"))
        .args(["build", "--locked", "--offline", "--jobs", "2"])
        .args(["--target", "wasm32-unknown-unknown"])
        .args(["--profile", "wasm-release"])
        .args(["-p", "surface-material-html", "--example", example])
        .arg("--target-dir")
        .arg(&out)
        .env("CARGO_BUILD_BUILD_DIR", &out)
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo runs");
    assert!(
        output.status.success(),
        "{example} does not build ({}). One possible cause: the target \
         wasm32-unknown-unknown is not installed. Output of cargo:\n{}{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let file = out.join(format!(
        "wasm32-unknown-unknown/wasm-release/examples/{example}.wasm"
    ));
    std::fs::read(file).expect("the module")
}

fn has(module: &[u8], mark: &[u8]) -> bool {
    module.windows(mark.len()).any(|part| part == mark)
}

/// Function names, source paths of panics, and one row of the grapheme table:
/// the skin tones, U+1F3FB to U+1F3FF.
const MARKS: [(&str, &[u8]); 3] = [
    (
        "the functions of unicode-segmentation",
        b"unicode_segmentation",
    ),
    (
        "the tables of unicode-segmentation",
        &[0xFB, 0xF3, 0x01, 0x00, 0xFF, 0xF3, 0x01, 0x00],
    ),
    ("the error of the counter", b"live_field_error"),
];

#[test]
fn only_a_field_with_a_counter_brings_the_code_that_counts() {
    let plain = module("size_probe_plain");
    let counter = module("size_probe_counter");
    println!(
        "plain: {} bytes, counter: {} bytes",
        plain.len(),
        counter.len()
    );
    // With no names, the marks below could not be found in either module.
    assert!(
        has(&plain, b"surface_material_html"),
        "the module has no names"
    );

    let missing: Vec<&str> = MARKS
        .iter()
        .filter(|(_, mark)| !has(&counter, mark))
        .map(|(what, _)| *what)
        .collect();
    assert_eq!(missing, [""; 0], "not found in the module with a counter");

    let found: Vec<&str> = MARKS
        .iter()
        .filter(|(_, mark)| has(&plain, mark))
        .map(|(what, _)| *what)
        .collect();
    assert_eq!(found, [""; 0], "found in the module without a counter");
}
