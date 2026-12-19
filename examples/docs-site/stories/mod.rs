//! The stories, one folder for each family. A new story is added here and in
//! `src/demos.rs`.

#[path = "buttons/story.rs"]
pub mod buttons;
#[path = "checkbox/story.rs"]
pub mod checkbox;

pub const ALL: [&crate::story::Story; 2] = [&buttons::STORY, &checkbox::STORY];

/// Folder name and story.
pub const FOLDERS: [(&str, &crate::story::Story); 2] =
    [("buttons", &buttons::STORY), ("checkbox", &checkbox::STORY)];
