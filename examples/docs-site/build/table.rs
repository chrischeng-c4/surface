//! The option table: the two forms side by side, with doc comments and notes.

use super::docs::{self, Note};
use super::source::Field;

#[derive(Debug)]
pub struct Row {
    pub name: String,
    pub canvas: Option<String>,
    pub html: Option<String>,
    /// Markup, or `-`.
    pub doc: String,
}

/// A line of Markdown as markup, without the paragraph around it.
pub fn inline(text: &str) -> String {
    // A rustdoc link has no target on the page: keep its name.
    let text = text.replace("[`", "`").replace("`]", "`");
    docs::markup("docs/material-web/x.md", &text)
        .trim()
        .trim_start_matches("<p>")
        .trim_end_matches("</p>")
        .to_owned()
}

/// The first sentence of a doc comment, from its first paragraph.
pub fn summary(doc: &str) -> String {
    let lines: Vec<&str> = doc.lines().take_while(|line| !line.is_empty()).collect();
    if lines.is_empty() {
        return "-".to_owned();
    }
    let line = lines.join(" ");
    match line.split_once(". ") {
        Some((first, _)) => inline(&format!("{first}.")),
        None => inline(&line),
    }
}

/// Rows in this order: canvas fields, HTML fields, canvas setters, HTML
/// setters. A note that names no row is an error.
pub fn build(
    story: &str,
    canvas: &[Field],
    html: &[Field],
    notes: &[Note],
) -> Result<Vec<Row>, String> {
    let mut names: Vec<&str> = Vec::new();
    for setter in [false, true] {
        for field in canvas.iter().chain(html).filter(|f| f.setter == setter) {
            if !names.contains(&field.name.as_str()) {
                names.push(&field.name);
            }
        }
    }
    if let Some(unknown) = notes
        .iter()
        .flat_map(|note| &note.names)
        .find(|name| !names.contains(&name.as_str()))
    {
        return Err(format!(
            "story `{story}`: a note names the option `{unknown}`, which does not exist"
        ));
    }
    Ok(names
        .into_iter()
        .map(|name| {
            let find = |fields: &[Field]| {
                let field = fields.iter().find(|f| f.name == name)?;
                Some((field.ty.clone(), field.doc.replace('\n', " ")))
            };
            let (canvas, html) = (find(canvas), find(html));
            let both = canvas.is_some() && html.is_some();
            let mut doc: Vec<String> = [("Canvas", &canvas), ("HTML", &html)]
                .into_iter()
                .filter_map(|(form, found)| {
                    let text = &found.as_ref()?.1;
                    let form = if both {
                        format!("{form}: ")
                    } else {
                        String::new()
                    };
                    (!text.is_empty()).then(|| format!("{form}{}", inline(text)))
                })
                .collect();
            doc.extend(
                notes
                    .iter()
                    .filter(|note| note.names.iter().any(|n| n == name))
                    .map(|note| format!("Note: {}", inline(&note.text))),
            );
            Row {
                name: name.to_owned(),
                canvas: canvas.map(|c| c.0),
                html: html.map(|h| h.0),
                doc: if doc.is_empty() {
                    "-".to_owned()
                } else {
                    doc.join("<br>")
                },
            }
        })
        .collect())
}
