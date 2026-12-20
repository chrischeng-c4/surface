//! The rules of a story. Each error names the story and the problem.

use crate::story::{Form, Forms, Line, Story};

use super::code;
use super::source::{self, Field};
use super::table::Row;

/// HTML previews of one story. Its code combinations are these times the
/// values of the two controls below, so at most 800.
pub const PREVIEW_LIMIT: usize = 100;
/// The line of a base file that the lines of the chosen values replace.
pub const MARKER: &str = "//@ options";
/// Above the last expression of a base file, and at the start of the code of a
/// value that puts another expression there.
pub const CALL: &str = "//@ call";

fn fail<T>(story: &str, problem: impl std::fmt::Display) -> Result<T, String> {
    Err(format!("story `{story}`: {problem}"))
}

/// The data of a story against its folder. `html` and `canvas` say whether the
/// folder has `html.rs` and `canvas.rs`.
pub fn story(story: &Story, folder: &str, html: bool, canvas: bool) -> Result<(), String> {
    let name = story.family;
    if name != folder {
        return fail(folder, format!("its family is `{name}`, not its folder"));
    }
    for (form, file, found) in [
        (Form::Html, "html.rs", html),
        (Form::Canvas, "canvas.rs", canvas),
    ] {
        match (story.forms.has(form), found) {
            (true, false) => return fail(name, format!("{file} is missing")),
            (false, true) => {
                return fail(name, format!("{file} exists, but `forms` leaves it out"))
            }
            _ => {}
        }
    }
    if let Forms::Only(_, reason) = story.forms {
        if reason.trim().is_empty() {
            return fail(name, "a story with one form needs a reason");
        }
    }
    for (at, control) in story.controls.iter().enumerate() {
        let id = control.id;
        if ["density", "theme"].contains(&id) || story.controls[..at].iter().any(|c| c.id == id) {
            return fail(name, format!("control `{id}` is there twice"));
        }
        if control.default >= control.values.len() {
            return fail(name, format!("control `{id}` has no default value"));
        }
        if let Some(only) = control.form {
            let other = control.values.iter().any(|value| match only {
                Form::Html => value.canvas.is_some(),
                Form::Canvas => value.html.is_some(),
            });
            if other {
                return fail(
                    name,
                    format!(
                        "control `{id}` is {} only, but has a line for the other form",
                        only.name()
                    ),
                );
            }
        }
    }
    Ok(())
}

pub fn limits(story: &Story) -> Result<(), String> {
    let previews: usize = story.controls.iter().map(|c| c.values.len()).product();
    if previews > PREVIEW_LIMIT {
        return fail(
            story.family,
            format!("{previews} HTML previews, and the limit is {PREVIEW_LIMIT}"),
        );
    }
    Ok(())
}

/// `preview.rs` reads each control by the ID of one of the story. A read by
/// position does not compile, because the values of a selection are private.
pub fn reads(story: &Story, preview: &str) -> Result<(), String> {
    let name = story.family;
    for call in preview.split(".chosen(").skip(1) {
        let call = call.split(')').next().unwrap_or_default();
        let Some(id) = call.split('"').nth(1) else {
            return fail(name, "preview.rs reads a control by a name in a variable");
        };
        if !story.controls.iter().any(|control| control.id == id) {
            return fail(name, format!("preview.rs reads the unknown control `{id}`"));
        }
    }
    Ok(())
}

/// The family of a story is in the family table, so that it gets a page.
pub fn listed(story: &Story, families: &[&str]) -> Result<(), String> {
    if !families.contains(&story.family) {
        return fail(story.family, "its family is not in the family table");
    }
    Ok(())
}

/// The text of `preview.rs`.
pub fn preview(story: &str, text: Option<String>) -> Result<String, String> {
    match text {
        Some(text) => Ok(text),
        None => fail(story, "preview.rs is missing"),
    }
}

/// The names that a line sets: `options.NAME`.
fn set_by(code: &str) -> Vec<&str> {
    code.split("options.")
        .skip(1)
        .map(|rest| {
            let end = rest
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .unwrap_or(rest.len());
            &rest[..end]
        })
        .collect()
}

/// Each option that a line of a control sets is in the source.
pub fn lines(story: &Story, canvas: &[Field], html: &[Field]) -> Result<(), String> {
    for control in story.controls {
        for value in control.values {
            let pairs: [(&Option<Line>, &[Field]); 2] =
                [(&value.canvas, canvas), (&value.html, html)];
            for (line, fields) in pairs {
                let Some(line) = line else { continue };
                let place = format!("control `{}` value `{}`", control.id, value.label);
                // Another builder call may take other types.
                if line.code.starts_with(CALL) {
                    continue;
                }
                let names = set_by(line.code);
                if let Some(unknown) = names.iter().find(|n| !fields.iter().any(|f| f.name == **n))
                {
                    return fail(
                        story.family,
                        format!("{place} names the unknown option `{unknown}`"),
                    );
                }
            }
        }
    }
    Ok(())
}

/// Each line of one form changes something of its base file: an option, a
/// binding or the builder call, which only one control may replace.
pub fn changes(story: &Story, form: Form, base: &str) -> Result<(), String> {
    let name = story.family;
    let bindings = code::bindings(code::body(base));
    let mut callers = 0;
    for control in story.controls {
        let mut calls = false;
        for value in control.values {
            let line = match form {
                Form::Html => &value.html,
                Form::Canvas => &value.canvas,
            };
            let Some(line) = line else { continue };
            let place = format!("control `{}` value `{}`", control.id, value.label);
            if line.code.starts_with(CALL) {
                if !base.lines().any(|l| l.trim() == CALL) {
                    return fail(
                        name,
                        format!("{place} needs a `{CALL}` line in the base file"),
                    );
                }
                calls = true;
            } else if set_by(line.code).is_empty()
                && !bindings
                    .iter()
                    .any(|b| code::uses(line.code, b).next().is_some())
            {
                return fail(name, format!("{place} changes nothing in the base file"));
            }
        }
        callers += usize::from(calls);
    }
    if callers > 1 {
        return fail(name, "only one control may replace the builder call");
    }
    Ok(())
}

/// The sample function of a base file: the `pub fn` that holds the marker.
/// A helper may stand above or below it.
pub fn sample(story: &str, file: &str, text: &str) -> Result<syn::ItemFn, String> {
    let parsed = syn::parse_file(text).or_else(|error| fail(story, format!("{file}: {error}")))?;
    let body = code::body(text);
    let name = body
        .strip_prefix("pub fn ")
        .and_then(|rest| rest.split(['(', '<']).next());
    let found = parsed.items.into_iter().find_map(|item| match item {
        syn::Item::Fn(item) if name.is_some_and(|name| item.sig.ident == name) => Some(item),
        _ => None,
    });
    match found {
        Some(item) => Ok(item),
        None => fail(
            story,
            format!("{file} needs a `pub fn` that holds the `{MARKER}` line"),
        ),
    }
}

/// A base file has one place for the lines of the chosen values.
pub fn marker(story: &str, file: &str, text: &str) -> Result<(), String> {
    let found = text.lines().filter(|line| line.trim() == MARKER).count();
    if found != 1 {
        return fail(story, format!("{file} needs one `{MARKER}` line"));
    }
    Ok(())
}

/// Each `pub` field of the named types has a row. It reads the source as text,
/// so that it does not depend on the reader that made the table.
pub fn table_complete(
    story: &str,
    rows: &[Row],
    types: &[&str],
    sources: &[(String, String)],
) -> Result<(), String> {
    for name in types {
        for field in source::public_field_names(name, sources) {
            if !rows.iter().any(|row| row.name == field) {
                return fail(
                    story,
                    format!("option `{field}` of `{name}` is not in the table"),
                );
            }
        }
    }
    Ok(())
}

/// The shared template names no story, no option type and no component class.
pub fn page_code(file: &str, text: &str, stories: &[&Story]) -> Result<(), String> {
    for story in stories {
        let types = &story.types;
        let mut names = vec![
            format!("\"{}\"", story.family),
            format!(".sm-{}", story.family.trim_end_matches('s')),
        ];
        names.extend(
            [types.canvas, types.html, types.other]
                .concat()
                .iter()
                .map(|name| name.to_string()),
        );
        if let Some(found) = names.iter().find(|name| text.contains(*name)) {
            return fail(story.family, format!("{file} names it (`{found}`)"));
        }
    }
    Ok(())
}
