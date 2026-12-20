//! What the build script reads from the source and the docs for one story.

use crate::story::Form;

/// One row of the option table.
pub struct Row {
    pub name: &'static str,
    /// The type in each form, or `None` when the form has no such option.
    pub canvas: Option<&'static str>,
    pub html: Option<&'static str>,
    /// Markup: the doc comment of the source and the note of the docs.
    pub doc: &'static str,
}

/// A public function that takes one of the option types.
pub struct Builder {
    pub name: &'static str,
    pub form: Form,
    /// First sentence of the doc comment, as markup.
    pub doc: &'static str,
    /// Path of the file in the repository.
    pub file: &'static str,
}

/// The builder that the page shows for one form.
pub struct Shown {
    pub form: Form,
    pub name: &'static str,
    pub returns: &'static str,
    pub file: &'static str,
}

/// The `Usage` and `Accessibility` headings, as markup.
pub struct Doc {
    pub path: &'static str,
    pub usage: &'static str,
    pub accessibility: &'static str,
}

pub struct Meta {
    pub rows: &'static [Row],
    pub builders: &'static [Builder],
    pub shown: &'static [Shown],
    pub doc: Option<Doc>,
    /// Style sheets of the HTML builder that the page shows.
    pub styles: &'static [&'static str],
}
