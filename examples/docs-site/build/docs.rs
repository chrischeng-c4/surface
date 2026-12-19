//! The `Usage`, `Accessibility` and `Options` headings of a docs page.

use pulldown_cmark::{html, CowStr, Event, LinkType, Options, Parser, Tag};

use super::REPO;

/// A list item under `Options`: the options it names and its text.
#[derive(Debug)]
pub struct Note {
    pub names: Vec<String>,
    pub text: String,
}

#[derive(Debug)]
pub struct Sections {
    pub usage: String,
    pub accessibility: String,
    pub notes: Vec<Note>,
}

/// The level and text of a heading line.
fn heading(line: &str) -> Option<(usize, &str)> {
    let level = line.len() - line.trim_start_matches('#').len();
    let text = line[level..].strip_prefix(' ')?;
    (level > 0).then(|| (level, text.trim()))
}

/// The lines below `name` at `level`, up to the next heading of that level or
/// a higher one. Fenced code holds no headings.
fn below<'a>(lines: &[&'a str], level: usize, name: &str) -> Option<Vec<&'a str>> {
    let mut fenced = false;
    let mut found = None::<Vec<&str>>;
    for line in lines {
        if line.starts_with("```") {
            fenced = !fenced;
        }
        let head = if fenced { None } else { heading(line) };
        match (&mut found, head) {
            (None, Some(head)) if head == (level, name) => found = Some(Vec::new()),
            (Some(_), Some((next, _))) if next <= level => break,
            (Some(body), _) => body.push(line),
            _ => {}
        }
    }
    found
}

/// `path`, as seen from the folder of `from`.
fn join(from: &str, path: &str) -> String {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in path.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                parts.pop();
            }
            name => parts.push(name),
        }
    }
    parts.join("/")
}

/// Markdown as markup in the styles of the site. A link to a file of the
/// repository leads to it on GitHub.
pub fn markup(path: &str, text: &str) -> String {
    let events = Parser::new_ext(text, Options::ENABLE_TABLES).map(|event| match event {
        Event::Start(Tag::Link {
            link_type,
            dest_url,
            title,
            id,
        }) if link_type != LinkType::Email
            && !["http://", "https://", "mailto:"]
                .iter()
                .any(|scheme| dest_url.starts_with(scheme)) =>
        {
            let target = match dest_url.strip_prefix('#') {
                Some(anchor) => format!("{path}#{anchor}"),
                None => join(path, &dest_url),
            };
            Event::Start(Tag::Link {
                link_type,
                dest_url: CowStr::from(format!("{REPO}/blob/main/{target}")),
                title,
                id,
            })
        }
        // Quotes too: page text with `id="` in code is not an attribute.
        Event::Code(code) => {
            let code = code
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('"', "&quot;");
            Event::InlineHtml(CowStr::from(format!("<code>{code}</code>")))
        }
        // Raw HTML of a source is text, not markup of the page.
        Event::Html(text) | Event::InlineHtml(text) => Event::Text(text),
        other => other,
    });
    let mut out = String::new();
    html::push_html(&mut out, events);
    out.replace("<h3>", "<h4>")
        .replace("</h3>", "</h4>")
        .replace("<ul>", "<ul class=\"plain\">")
        .replace(
            "<table>",
            "<div class=\"scrollbox\"><table class=\"tbl\" style=\"min-width:0\">",
        )
        .replace("</table>", "</table></div>")
}

fn notes(lines: &[&str]) -> Vec<Note> {
    let mut items: Vec<String> = Vec::new();
    let mut open = false;
    for line in lines {
        if let Some(item) = line.strip_prefix("- ") {
            items.push(item.trim().to_owned());
            open = true;
        } else if open && line.starts_with("  ") {
            let last = items.last_mut().expect("an open item");
            last.push(' ');
            last.push_str(line.trim());
        } else {
            open = false;
        }
    }
    items
        .iter()
        .filter_map(|item| {
            let (head, text) = item.split_once(": ")?;
            // Only an item that starts with names in backticks is a note.
            let names: Option<Vec<String>> = head
                .split(", ")
                .map(|name| Some(name.strip_prefix('`')?.strip_suffix('`')?.to_owned()))
                .collect();
            Some(Note {
                names: names?,
                text: text.to_owned(),
            })
        })
        .collect()
}

/// Reads the headings of one family. `within` is the `##` heading that holds
/// the family in a page about several.
pub fn sections(
    story: &str,
    path: &str,
    within: Option<&str>,
    text: &str,
) -> Result<Sections, String> {
    let all: Vec<&str> = text.lines().collect();
    let (lines, level) = match within {
        Some(name) => (
            below(&all, 2, name)
                .ok_or_else(|| format!("story `{story}`: {path} has no `{name}` heading"))?,
            3,
        ),
        None => (all, 2),
    };
    let part = |name: &str| {
        below(&lines, level, name)
            .map(|body| markup(path, &body.join("\n")))
            .ok_or_else(|| format!("story `{story}`: {path} has no `{name}` heading"))
    };
    Ok(Sections {
        usage: part("Usage")?,
        accessibility: part("Accessibility")?,
        notes: below(&lines, level, "Options").map_or_else(Vec::new, |body| notes(&body)),
    })
}
