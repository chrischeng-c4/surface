//! Builds one of the small WebAssembly modules of the examples, for the tests
//! that read its bytes.

use std::path::Path;
use std::process::Command;

/// Builds the example `example` in the browser release profile and reads it.
/// `folder` is the build folder of one test file, so the files do not wait for
/// each other.
pub fn module(folder: &str, example: &str) -> Vec<u8> {
    // A directory of its own, so this build does not wait for the outer one.
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join(folder);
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

pub fn has(module: &[u8], mark: &[u8]) -> bool {
    module.windows(mark.len()).any(|part| part == mark)
}
