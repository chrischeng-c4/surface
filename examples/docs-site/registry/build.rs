//! Finds the story folders and declares one module for each. The docs site and
//! its build script both depend on this crate, so a new folder is enough.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::{env, fs};

fn main() {
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("set by cargo"));
    let stories = manifest.join("../stories");
    println!("cargo:rerun-if-changed={}", stories.display());
    let mut folders: Vec<String> = fs::read_dir(&stories)
        .expect("the stories folder")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.join("story.rs").is_file())
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    folders.sort();

    let mut out = String::new();
    let (mut all, mut named) = (String::new(), String::new());
    for folder in &folders {
        let module = folder.replace('-', "_");
        let path = stories.join(folder).join("story.rs");
        writeln!(out, "#[path = {path:?}]\npub mod {module};").unwrap();
        write!(all, "&{module}::STORY, ").unwrap();
        write!(named, "({folder:?}, &{module}::STORY), ").unwrap();
    }
    let count = folders.len();
    writeln!(
        out,
        "pub const ALL: [&crate::story::Story; {count}] = [{all}];"
    )
    .unwrap();
    writeln!(out, "/// Folder name and story.").unwrap();
    writeln!(
        out,
        "pub const FOLDERS: [(&str, &crate::story::Story); {count}] = [{named}];"
    )
    .unwrap();
    let dir = PathBuf::from(env::var_os("OUT_DIR").expect("set by cargo"));
    fs::write(dir.join("stories.rs"), out).expect("the output folder");
}
