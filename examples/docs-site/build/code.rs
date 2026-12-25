//! The text of one copy of a base file.

use std::fmt::Write as _;

use crate::story::Line;

use super::check;

/// `use path::{..};` as rustfmt writes it.
fn import(path: &str, names: &[String]) -> String {
    let line = format!("use {path}::{{{}}};", names.join(", "));
    if line.len() < 99 {
        return line;
    }
    let mut out = format!("use {path}::{{\n");
    // Names that all fit on one row may fill the whole width.
    let all = names.join(", ");
    if all.len() <= 95 {
        return out + &format!("    {all},\n}};");
    }
    let mut row = String::new();
    for name in names {
        if !row.is_empty() && row.len() + name.len() + 2 > 95 {
            writeln!(out, "    {row}").unwrap();
            row.clear();
        }
        if !row.is_empty() {
            row.push(' ');
        }
        row.push_str(name);
        row.push(',');
    }
    write!(out, "    {row}\n}};").unwrap();
    out
}

/// Adds `names` to the `use` line of `path`, in the order of rustfmt.
fn add_uses(text: &str, path: &str, names: &[&str]) -> String {
    let start = text
        .find(&format!("use {path}::{{"))
        .unwrap_or_else(|| panic!("no `use {path}::{{..}}` in\n{text}"));
    let end = start + text[start..].find("};").expect("a closed import") + 2;
    let open = start + text[start..].find('{').unwrap() + 1;
    let mut all: Vec<String> = text[open..end - 2]
        .split(',')
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .chain(names.iter().map(|name| name.to_string()))
        .collect();
    all.sort_by_key(|name| (name.starts_with(char::is_uppercase), name.clone()));
    all.dedup();
    format!("{}{}{}", &text[..start], import(path, &all), &text[end..])
}

/// Calls that change a `Vec` in place.
const CHANGES: [&str; 8] = [
    "push", "insert", "remove", "retain", "truncate", "pop", "clear", "extend",
];

fn in_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The text after each use of the word `name` that is not a field of another
/// value, and the text before it.
pub fn uses<'a>(code: &'a str, name: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
    code.match_indices(name).filter_map(move |(at, _)| {
        let (before, after) = (&code[..at], &code[at + name.len()..]);
        let joined = before.ends_with(|c| in_name(c) || c == '.') || after.starts_with(in_name);
        (!joined).then_some((before, after))
    })
}

/// The names that the `let` lines of a base file bind.
pub fn bindings(base: &str) -> Vec<&str> {
    base.lines()
        .filter_map(|line| {
            let rest = line.trim_start().strip_prefix("let ")?;
            let rest = rest.strip_prefix("mut ").unwrap_or(rest);
            let end = rest.find(|c| !in_name(c)).unwrap_or(rest.len());
            (end > 0).then(|| &rest[..end])
        })
        .collect()
}

/// The sample function of a base file and what follows it: from the last
/// `pub fn` above the marker. The whole text when there is none.
pub fn body(base: &str) -> &str {
    let marker = base.find(check::MARKER).unwrap_or(0);
    let start = base[..marker]
        .match_indices("pub fn ")
        .filter(|(at, _)| *at == 0 || base[..*at].ends_with('\n'))
        .last()
        .map_or(0, |(at, _)| at);
    &base[start..]
}

/// Whether `code` changes the binding `name`, so that it needs `mut`.
fn changes(code: &str, name: &str) -> bool {
    uses(code, name).any(|(before, mut after)| {
        if before.trim_end().ends_with("let") {
            return false;
        }
        // The path below the binding: `.field` and `[index]`.
        loop {
            if let Some(rest) = after.strip_prefix('.') {
                let end = rest.find(|c| !in_name(c)).unwrap_or(rest.len());
                if rest[end..].starts_with('(') {
                    return CHANGES.contains(&&rest[..end]);
                }
                after = &rest[end..];
            } else if let Some(rest) = after.strip_prefix('[') {
                after = rest.split_once(']').map_or("", |(_, after)| after);
            } else {
                break;
            }
        }
        let after = after.trim_start();
        after.starts_with('=') && !after.starts_with("==")
    })
}

/// The base file with the lines of the chosen values in place of the markers.
pub fn copy(base: &str, path: &str, lines: &[&Line], extra: &[&str]) -> String {
    let mut chosen = String::new();
    let mut call = None;
    let mut names: Vec<&str> = extra.to_vec();
    for line in lines {
        if let Some(other) = line.code.strip_prefix(check::CALL) {
            call = Some(other.trim_start());
        } else {
            writeln!(chosen, "    {}", line.code).unwrap();
        }
        names.extend(line.uses);
    }
    let marker = format!("    {}\n", check::MARKER);
    let mut out = base.replace(&marker, &chosen);
    let marker = format!("    {}\n", check::CALL);
    if let Some(at) = out.find(&marker) {
        match call {
            // The other expression takes the place of the last one.
            Some(call) => {
                let end = at + out[at..].find("\n}").expect("the end of the function");
                out.replace_range(at..end, &format!("    {call}"));
            }
            None => out.replace_range(at..at + marker.len(), ""),
        }
    }
    // Only the bindings of the sample function, not those of a helper.
    let body = body(base);
    let changed: Vec<&str> = bindings(body)
        .into_iter()
        .filter(|name| lines.iter().any(|line| changes(line.code, name)))
        .collect();
    let mut sample = out.split_off(base.len() - body.len());
    for name in changed {
        for after in [" =", ":"] {
            let from = format!("let {name}{after}");
            sample = sample.replacen(&from, &format!("let mut {name}{after}"), 1);
        }
    }
    out += &sample;
    add_uses(&out, path, &names)
}

/// The style sheet of the builders in one source file of the HTML crate.
pub fn style(source: &str) -> String {
    let name = source.rsplit('/').next().unwrap_or(source);
    let name = name.trim_end_matches(".rs").replace('_', "-");
    format!("crates/surface-material-html/assets/css/{name}.css")
}
