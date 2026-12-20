//! The parts of the build script that the tests also use.

pub mod check;
pub mod code;
pub mod docs;
pub mod source;
pub mod table;

/// Files of the shared page template. They must not name a component.
pub const PAGE_CODE: [&str; 7] = [
    "src/template.rs",
    "src/markup.rs",
    "src/scene.rs",
    "src/web.rs",
    "src/story.rs",
    "assets/site.js",
    "assets/site.css",
];

pub const REPO: &str = "https://github.com/chrischeng-c4/surface";
