//! Line breaks and indents for the "HTML output" view (issue 538). The rules
//! are in `docs/docs-site.md`: a break goes between the children of a block
//! element only, and inside a start tag that is too long. Nothing is added to
//! a text or to an attribute value.

use surface_material_html::{render_node, Node, Plain};

/// A start tag longer than this, with the indent of its line, is split.
const WIDTH: usize = 80;
/// Besides these, each `surface-*` element is a block.
const BLOCKS: [&str; 7] = [
    "div", "dialog", "svg", "ul", "fieldset", "article", "section",
];
const VOID: [&str; 13] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];

enum Item<'a> {
    Element {
        name: &'a str,
        /// Each one as written, such as `id="a"` or `disabled`.
        attributes: Vec<&'a str>,
        /// What ends the start tag: `>` or `/>`.
        end: &'static str,
        /// `None` when the element has no end tag.
        children: Option<Vec<Item<'a>>>,
    },
    Text(&'a str),
}

/// The items of markup that `render_node` writes. A `<` in it always starts a
/// tag, and a `"` in a tag always bounds a value, because both are escaped
/// everywhere else.
fn items<'a>(rest: &mut &'a str) -> Vec<Item<'a>> {
    let mut items = Vec::new();
    while !rest.is_empty() && !rest.starts_with("</") {
        if !rest.starts_with('<') {
            let end = rest.find('<').unwrap_or(rest.len());
            items.push(Item::Text(&rest[..end]));
            *rest = &rest[end..];
            continue;
        }
        let mut quoted = false;
        let close = rest
            .find(|c| {
                quoted ^= c == '"';
                !quoted && c == '>'
            })
            .expect("a closed tag");
        let inside = &rest[1..close];
        *rest = &rest[close + 1..];
        let (inside, end) = match inside.strip_suffix('/') {
            Some(inside) => (inside, "/>"),
            None => (inside, ">"),
        };
        let name = &inside[..inside.find(' ').unwrap_or(inside.len())];
        let mut attributes = Vec::new();
        let mut list = inside[name.len()..].trim_start();
        while !list.is_empty() {
            let mut quoted = false;
            let length = list
                .find(|c| {
                    quoted ^= c == '"';
                    !quoted && c == ' '
                })
                .unwrap_or(list.len());
            attributes.push(&list[..length]);
            list = list[length..].trim_start();
        }
        let children = (end == ">" && !VOID.contains(&name)).then(|| {
            let children = self::items(rest);
            let close = rest.find('>').expect("an end tag");
            *rest = &rest[close + 1..];
            children
        });
        items.push(Item::Element {
            name,
            attributes,
            end,
            children,
        });
    }
    items
}

/// Writes `item` on a line that starts with `indent` spaces. `inline`: an
/// element around it is on one line, so it gets no break between children.
fn write(item: &Item<'_>, indent: usize, inline: bool, out: &mut String) {
    let (name, attributes, end, children) = match item {
        Item::Text(text) => return out.push_str(text),
        Item::Element {
            name,
            attributes,
            end,
            children,
        } => (name, attributes, end, children),
    };
    let length = indent
        + 1
        + name.chars().count()
        + attributes
            .iter()
            .map(|a| 1 + a.chars().count())
            .sum::<usize>()
        + end.len();
    let before = if length > WIDTH {
        format!("\n{}", " ".repeat(indent + 4))
    } else {
        " ".to_owned()
    };
    out.push('<');
    out.push_str(name);
    for attribute in attributes {
        out.push_str(&before);
        out.push_str(attribute);
    }
    out.push_str(end);
    let Some(children) = children else { return };
    let block = !inline
        && (BLOCKS.contains(name) || name.starts_with("surface-"))
        && !children.is_empty()
        && children
            .iter()
            .all(|child| matches!(child, Item::Element { .. }));
    for child in children {
        if block {
            out.push('\n');
            out.push_str(&" ".repeat(indent + 2));
            write(child, indent + 2, false, out);
        } else {
            write(child, indent, true, out);
        }
    }
    if block {
        out.push('\n');
        out.push_str(&" ".repeat(indent));
    }
    out.push_str("</");
    out.push_str(name);
    out.push('>');
}

/// `markup`, as `render_node` writes it, over lines. Each element or text at
/// the top starts a line.
pub(crate) fn format(mut markup: &str) -> String {
    let mut out = String::new();
    for item in items(&mut markup) {
        if !out.is_empty() {
            out.push('\n');
        }
        write(&item, 0, false, &mut out);
    }
    out
}

/// The markup of `node` over lines.
pub fn lay_out(node: &Node<Plain>) -> String {
    format(&render_node(node))
}
