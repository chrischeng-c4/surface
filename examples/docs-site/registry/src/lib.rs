//! The story types and the stories of the docs site.

#[path = "../../src/story.rs"]
pub mod story;

/// One module for each folder of `../stories`.
pub mod stories {
    include!(concat!(env!("OUT_DIR"), "/stories.rs"));
}
