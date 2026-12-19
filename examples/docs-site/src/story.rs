//! What a story is: the data of one component page.
//! `stories/<family id>/story.rs` holds one [`Story`]. The build script and the
//! package both compile these types.

/// One change that a value makes to the code of one form.
pub struct Line {
    pub code: &'static str,
    /// Names to add to the `use` line.
    pub uses: &'static [&'static str],
}

pub struct Value {
    pub label: &'static str,
    /// `None`: this value adds nothing to this form.
    pub html: Option<Line>,
    pub canvas: Option<Line>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Html,
    Canvas,
}

impl Form {
    pub fn name(self) -> &'static str {
        match self {
            Self::Html => "HTML",
            Self::Canvas => "Canvas",
        }
    }
}

pub struct Control {
    pub id: &'static str,
    pub label: &'static str,
    /// `Some`: the control changes this form only, and the page says so.
    pub form: Option<Form>,
    pub default: usize,
    pub values: &'static [Value],
}

/// The forms of a story. A story with one form says why.
pub enum Forms {
    Both,
    Only(Form, &'static str),
}

impl Forms {
    pub fn has(&self, form: Form) -> bool {
        match self {
            Self::Both => true,
            Self::Only(only, _) => *only == form,
        }
    }
}

/// Names of option types in the source.
pub struct Types {
    /// Canvas types of the builder that the page shows.
    pub canvas: &'static [&'static str],
    /// HTML types of the builder that the page shows.
    pub html: &'static [&'static str],
    /// Types of the other builders of the family.
    pub other: &'static [&'static str],
}

pub struct Story {
    pub family: &'static str,
    pub lede: &'static str,
    pub forms: Forms,
    /// Markdown file, and the heading that holds this family. `None`: the page
    /// has no usage and accessibility part.
    pub doc: Option<(&'static str, Option<&'static str>)>,
    pub types: Types,
    pub controls: &'static [Control],
}
