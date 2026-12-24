//! Acceptance tests of the "HTML output" view (issue 538), on the built pages.
//! The table "Tests" in `docs/docs-site.md` lists what they cover.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use surface_docs_site::{
    coverage::{Coverage, JSON},
    demos::DEMOS,
    markup::lay_out,
    pages::{self, Build},
    template::Selection,
};
use surface_material_html::{render_node, Element, Node, Plain};

/// The elements that may have a break between their children.
const BLOCKS: [&str; 7] = [
    "div", "dialog", "svg", "ul", "fieldset", "article", "section",
];
const DENSITIES: [&str; 4] = ["0", "-1", "-2", "-3"];
const LINK: &str =
    "https://github.com/chrischeng-c4/surface/blob/main/docs/consuming.md#use-the-html-without-rust";
const SUBMIT: &str = "Buttons and menu entries have <span class=\"mono\">type=\"submit\"</span>";
const TRIGGER_NOTE: &str =
    "The first button opens the dialog. The Rust code above does not make it.";

fn site() -> BTreeMap<String, String> {
    let coverage = Coverage::parse(JSON).unwrap();
    pages::render(
        &coverage,
        &Build {
            script: "pkg/site.js",
        },
    )
    .unwrap()
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

#[derive(Debug, PartialEq)]
enum Part {
    Element {
        tag: String,
        /// As a set: the order of attributes does not matter.
        attributes: BTreeSet<String>,
        children: Vec<Part>,
    },
    Text(String),
}

fn is_void(tag: &str) -> bool {
    ["br", "hr", "img", "input", "meta", "link", "source"].contains(&tag)
}

/// The tree of markup that `render_node` writes, with or without line breaks.
fn parse(markup: &str) -> Vec<Part> {
    let mut stack: Vec<(String, BTreeSet<String>, Vec<Part>)> =
        vec![(String::new(), BTreeSet::new(), Vec::new())];
    let mut rest = markup;
    while !rest.is_empty() {
        let Some(tail) = rest.strip_prefix('<') else {
            let end = rest.find('<').unwrap_or(rest.len());
            stack
                .last_mut()
                .unwrap()
                .2
                .push(Part::Text(rest[..end].to_owned()));
            rest = &rest[end..];
            continue;
        };
        let mut quoted = false;
        let end = tail
            .char_indices()
            .find(|(_, c)| {
                quoted ^= *c == '"';
                !quoted && *c == '>'
            })
            .expect("a closed tag")
            .0;
        let inside = &tail[..end];
        rest = &tail[end + 1..];
        if let Some(name) = inside.strip_prefix('/') {
            let (tag, attributes, children) = stack.pop().unwrap();
            assert_eq!(tag, name, "unbalanced: {markup}");
            stack.last_mut().unwrap().2.push(Part::Element {
                tag,
                attributes,
                children,
            });
            continue;
        }
        let (inside, closed) = match inside.strip_suffix('/') {
            Some(inside) => (inside, true),
            None => (inside, false),
        };
        let name_end = inside.find(char::is_whitespace).unwrap_or(inside.len());
        let tag = inside[..name_end].to_owned();
        let mut attributes = BTreeSet::new();
        let mut list = inside[name_end..].trim_start();
        while !list.is_empty() {
            let end = list
                .find(|c: char| c.is_whitespace() || c == '=')
                .unwrap_or(list.len());
            let end = if list[end..].starts_with("=\"") {
                end + 2 + list[end + 2..].find('"').expect("a closing quote") + 1
            } else {
                end
            };
            assert!(attributes.insert(list[..end].to_owned()), "{markup}");
            list = list[end..].trim_start();
        }
        if closed || is_void(&tag) {
            stack.last_mut().unwrap().2.push(Part::Element {
                tag,
                attributes,
                children: Vec::new(),
            });
        } else {
            stack.push((tag, attributes, Vec::new()));
        }
    }
    assert_eq!(stack.len(), 1, "unclosed: {markup}");
    stack.pop().unwrap().2
}

/// Without the space that the view adds: a text of white space that starts a
/// new line.
fn without_breaks(parts: Vec<Part>) -> Vec<Part> {
    parts
        .into_iter()
        .filter(|part| !matches!(part, Part::Text(t) if t.starts_with('\n') && t.trim().is_empty()))
        .map(|part| match part {
            Part::Element {
                tag,
                attributes,
                children,
            } if tag != "textarea" => Part::Element {
                tag,
                attributes,
                children: without_breaks(children),
            },
            other => other,
        })
        .collect()
}

/// Calls `change` on the first element, in document order, that it accepts.
fn first(parts: &mut [Part], change: &mut dyn FnMut(&str, &mut BTreeSet<String>) -> bool) -> bool {
    parts.iter_mut().any(|part| match part {
        Part::Element {
            tag,
            attributes,
            children,
        } => change(tag, attributes) || first(children, change),
        Part::Text(_) => false,
    })
}

fn has_class(attributes: &BTreeSet<String>, class: &str) -> bool {
    attributes.iter().any(|attribute| {
        attribute
            .strip_prefix("class=\"")
            .is_some_and(|list| list.trim_end_matches('"').split(' ').any(|c| c == class))
    })
}

/// What the view should show: the preview markup without the site parts, with
/// the density that the page script sets on the live preview.
fn expected(page: &str, preview_key: &str, density: usize) -> Vec<Part> {
    let template = page
        .split_once(&format!("<template data-preview=\"{preview_key}\">"))
        .unwrap_or_else(|| panic!("no preview {preview_key}"))
        .1
        .split_once("</template>")
        .unwrap()
        .0;
    let mut parts = parse(template);
    let target = page
        .split_once("id=\"html-preview\" data-density=\".")
        .map(|(_, rest)| rest.split('"').next().unwrap());
    let level = DENSITIES[density];
    let attribute = format!("data-sm-density=\"{level}\"");
    let dense = density != 0 && target.is_some();
    if dense {
        let target = target.unwrap();
        assert!(first(&mut parts, &mut |_, attributes| {
            let found = has_class(attributes, target);
            if found {
                attributes.insert(attribute.clone());
            }
            found
        }));
    }
    // `div.ovtrig` is the site's; the trigger takes its density.
    let trigger = matches!(&parts[0], Part::Element { attributes, .. } if attributes.contains("class=\"ovtrig\""));
    if trigger {
        let Part::Element { children, .. } = parts.remove(0) else {
            unreachable!()
        };
        let mut children = children;
        if dense {
            assert!(first(&mut children, &mut |_, attributes| {
                attributes.insert(attribute.clone());
                true
            }));
        }
        for (at, child) in children.into_iter().enumerate() {
            parts.insert(at, child);
        }
    }
    parts
}

/// The page of each family with an HTML demo, its code file and its texts.
struct Views {
    family: &'static str,
    page: String,
    code: serde_json::Map<String, serde_json::Value>,
    texts: BTreeMap<String, String>,
}

fn views() -> Vec<Views> {
    let mut site = site();
    DEMOS
        .iter()
        .filter(|demo| demo.node.is_some())
        .map(|demo| {
            let family = demo.story.family;
            let page = site.remove(&format!("components/{family}.html")).unwrap();
            let code: serde_json::Value =
                serde_json::from_str(&site[&format!("assets/{family}-code.json")]).unwrap();
            let code = code.as_object().unwrap().clone();
            let texts = code
                .get("html")
                .and_then(serde_json::Value::as_object)
                .unwrap_or_else(|| panic!("{family}: the code file has no `html` object"))
                .iter()
                .map(|(key, text)| (key.clone(), text.as_str().unwrap().to_owned()))
                .collect();
            Views {
                family,
                page,
                code,
                texts,
            }
        })
        .collect()
}

/// The text of the `code-markup` block of a page.
fn block(page: &str) -> String {
    let start = page
        .find("<code id=\"code-markup\">")
        .expect("a markup block")
        + "<code id=\"code-markup\">".len();
    let end = start + page[start..].find("</code>").unwrap();
    unescape(&page[start..end])
}

/// The key of the text of the default values.
fn default_key(family: &str) -> String {
    let demo = DEMOS.iter().find(|d| d.story.family == family).unwrap();
    let selection = Selection::of(demo.story);
    format!("{}|0", selection.preview_key())
}

#[test]
fn every_view_parses_to_the_preview_of_its_values() {
    for view in views() {
        let demo = DEMOS
            .iter()
            .find(|d| d.story.family == view.family)
            .unwrap();
        let combinations: BTreeSet<(String, usize)> = Selection::all(demo.story)
            .iter()
            .map(|s| (s.preview_key(), s.density))
            .collect();
        assert_eq!(view.texts.len(), combinations.len(), "{}", view.family);
        for (preview_key, density) in combinations {
            let key = format!("{preview_key}|{density}");
            let text = &view.texts[&key];
            assert_eq!(
                without_breaks(parse(text)),
                expected(&view.page, &preview_key, density),
                "{} {key}:\n{text}",
                view.family
            );
        }
        assert_eq!(block(&view.page), view.texts[&default_key(view.family)]);
    }
}

#[test]
fn the_html_object_is_the_only_new_key_of_a_code_file() {
    for view in views() {
        let demo = DEMOS
            .iter()
            .find(|d| d.story.family == view.family)
            .unwrap();
        assert_eq!(
            view.code.len(),
            Selection::all(demo.story).len() + 1,
            "{}",
            view.family
        );
        for selection in Selection::all(demo.story) {
            assert!(view.code.contains_key(&selection.key()));
        }
    }
}

/// A control that changes the markup changes the text, and only such a one.
#[test]
fn the_texts_differ_when_the_markup_differs() {
    for view in views() {
        let markups: BTreeSet<String> = view
            .texts
            .keys()
            .map(|key| {
                let (preview_key, density) = key.rsplit_once('|').unwrap();
                format!(
                    "{:?}",
                    expected(&view.page, preview_key, density.parse().unwrap())
                )
            })
            .collect();
        let texts: BTreeSet<&String> = view.texts.values().collect();
        assert_eq!(texts.len(), markups.len(), "{}", view.family);
        assert!(texts.len() > 1, "{}", view.family);
    }
}

#[test]
fn no_view_breaks_inside_an_element_with_text_or_outside_the_list() {
    fn check(parts: &[Part], family: &str) {
        for part in parts {
            let Part::Element { tag, children, .. } = part else {
                continue;
            };
            let has_text = children.iter().any(
                |c| matches!(c, Part::Text(t) if !(t.starts_with('\n') && t.trim().is_empty())),
            );
            let has_element = children.iter().any(|c| matches!(c, Part::Element { .. }));
            let listed = BLOCKS.contains(&tag.as_str()) || tag.starts_with("surface-");
            if (has_text || !has_element || !listed) && tag != "textarea" {
                assert!(
                    !children.iter().any(
                        |c| matches!(c, Part::Text(t) if t.starts_with('\n') && t.trim().is_empty())
                    ),
                    "{family}: a break inside <{tag}>"
                );
            }
            check(children, family);
        }
    }
    for view in views() {
        for text in view.texts.values() {
            check(&parse(text), view.family);
        }
    }
}

fn element(
    tag: &'static str,
    attributes: &[(&'static str, &'static str)],
    children: Vec<Node<Plain>>,
) -> Node<Plain> {
    let element = attributes
        .iter()
        .fold(Element::<Plain>::new(tag), |element, (name, value)| {
            element.attr(*name, *value)
        });
    element.children(children).into_node()
}

fn span(text: &'static str) -> Node<Plain> {
    element("span", &[], vec![Node::text(text)])
}

#[test]
fn an_element_that_is_not_a_block_stays_on_one_line() {
    for tag in ["button", "label", "p", "span", "h2", "a", "option", "pre"] {
        let node = element(tag, &[], vec![span("a"), span("b")]);
        assert_eq!(lay_out(&node), render_node(&node), "{tag}");
    }
    let node = element("div", &[], vec![span("a"), Node::text(" b")]);
    assert_eq!(
        lay_out(&node),
        render_node(&node),
        "a div with a text child"
    );
}

#[test]
fn a_block_has_one_child_on_each_line() {
    let node = element(
        "div",
        &[],
        vec![
            element("surface-x", &[], vec![span("a")]),
            element("svg", &[], vec![element("path", &[("d", "M0")], vec![])]),
        ],
    );
    assert_eq!(
        lay_out(&node),
        "<div>\n  <surface-x>\n    <span>a</span>\n  </surface-x>\n  <svg>\n    <path d=\"M0\"/>\n  </svg>\n</div>"
    );
}

/// A list, a radio group and a card are not one long line (issue 610).
#[test]
fn a_list_a_group_and_a_card_break_between_their_children() {
    for tag in ["ul", "fieldset", "article", "section"] {
        let node = element(tag, &[], vec![span("a"), span("b")]);
        assert_eq!(
            lay_out(&node),
            format!("<{tag}>\n  <span>a</span>\n  <span>b</span>\n</{tag}>"),
        );
    }
    let node = element("li", &[], vec![span("a"), span("b")]);
    assert_eq!(lay_out(&node), render_node(&node), "li");
}

#[test]
fn a_long_start_tag_has_one_attribute_on_each_line() {
    let long = "sm-button sm-button--filled sm-button--small sm-button--round";
    let node = element(
        "surface-button",
        &[("class", "sm-button-host")],
        vec![element(
            "button",
            &[
                ("id", "delete-trigger"),
                ("type", "submit"),
                ("class", long),
                ("data-sm-dialog-open", "delete"),
            ],
            vec![element(
                "span",
                &[("class", "sm-button__label")],
                vec![Node::text("Delete item")],
            )],
        )],
    );
    assert_eq!(
        lay_out(&node),
        format!(
            "<surface-button class=\"sm-button-host\">\n  <button\n      id=\"delete-trigger\"\n      type=\"submit\"\n      class=\"{long}\"\n      data-sm-dialog-open=\"delete\"><span class=\"sm-button__label\">Delete item</span></button>\n</surface-button>"
        )
    );
}

/// The limit is 80 characters for the indent and the tag, and a tag inside a
/// one-line element counts the indent of that line.
#[test]
fn the_limit_counts_the_indent_and_the_characters_of_the_tag() {
    let tag = |length: usize| {
        let value: String = "é".repeat(length - "<i x=\"\">".len());
        Element::<Plain>::new("i").attr("x", value).into_node()
    };
    let fits = element("p", &[], vec![Node::text("t"), tag(80)]);
    assert_eq!(lay_out(&fits), render_node(&fits), "80 fits at indent 0");
    let long = element("p", &[], vec![Node::text("t"), tag(81)]);
    assert!(
        lay_out(&long).contains("<i\n    x=\""),
        "{}",
        lay_out(&long)
    );
    let inside = element("div", &[], vec![element("p", &[], vec![tag(79)])]);
    assert!(
        lay_out(&inside).contains("\n  <p><i\n      x=\""),
        "{}",
        lay_out(&inside)
    );
}

#[test]
fn a_textarea_is_written_as_render_node_writes_it() {
    let node = element(
        "div",
        &[],
        vec![element(
            "textarea",
            &[("name", "a")],
            vec![Node::text("\nfirst <line>\n\n  indented")],
        )],
    );
    let textarea = render_node(&node);
    let textarea = textarea
        .trim_start_matches("<div>")
        .trim_end_matches("</div>");
    assert_eq!(lay_out(&node), format!("<div>\n  {textarea}\n</div>"));
    assert!(textarea.starts_with("<textarea name=\"a\">\n\nfirst"));
}

#[test]
fn text_and_attributes_keep_the_entities_of_render_node() {
    let node = element(
        "p",
        &[("title", "a <b> & \"c\" 'd'")],
        vec![Node::text("e <f> & \"g\" 'h'")],
    );
    assert_eq!(lay_out(&node), render_node(&node));
    assert!(lay_out(&node).contains("&lt;f&gt; &amp; &quot;g&quot; &#39;h&#39;"));
}

#[test]
fn no_view_holds_a_part_or_an_id_of_the_site() {
    for view in views() {
        for text in view.texts.values() {
            for part in [
                "ovjs",
                "ovtrig",
                "noscript",
                "-open\"",
                "data-preview",
                "<template",
            ] {
                assert!(!text.contains(part), "{}: {part}\n{text}", view.family);
            }
        }
    }
}

#[test]
fn the_note_says_what_else_a_page_needs() {
    for view in views() {
        let start = view.page.find("<details class=\"htmlout\">").unwrap();
        let note = &view.page[start..];
        let note = &note[..note.find("<pre").unwrap()];
        for text in [
            "This is the HTML that the builder writes for the values above.",
            "surface-material.css",
            "surface-elements.js",
            "each ID must be unique on your page",
            "The markup can change between versions before 1.0.",
            "Light or dark follows",
            ">Use without Rust</a>",
            LINK,
        ] {
            assert!(note.contains(text), "{}: no {text}\n{note}", view.family);
        }
        let submits = view.texts.values().any(|t| t.contains("type=\"submit\""));
        assert_eq!(note.contains(SUBMIT), submits, "{}", view.family);
        assert_eq!(
            note.contains(TRIGGER_NOTE),
            view.family == "dialogs",
            "{}",
            view.family
        );
    }
    let submits: BTreeSet<&str> = views()
        .iter()
        .filter(|v| v.texts.values().any(|t| t.contains("type=\"submit\"")))
        .map(|v| v.family)
        .collect();
    // A card action and an action row are buttons too.
    assert_eq!(submits, BTreeSet::from(["buttons", "cards", "lists"]));
}

#[test]
fn the_link_of_the_note_names_a_heading_of_a_file_of_the_repository() {
    let (file, anchor) = LINK
        .split_once("/blob/main/")
        .unwrap()
        .1
        .split_once('#')
        .unwrap();
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(file),
    )
    .unwrap_or_else(|error| panic!("{file}: {error}"));
    let slug = |heading: &str| {
        heading
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-')
            .collect::<String>()
            .replace(' ', "-")
    };
    assert!(
        text.lines()
            .filter_map(|line| line.strip_prefix('#'))
            .any(|line| slug(line.trim_start_matches('#').trim()) == anchor),
        "{file} has no heading for #{anchor}"
    );
}

/// The Rust code comes first and open, then the view, closed, in the HTML card
/// only. The text is in the page, so it shows without a script.
#[test]
fn the_view_stands_below_the_rust_code_and_starts_closed() {
    for view in views() {
        let page = view.page.split("<template").next().unwrap();
        let code = &page[page.find("aria-labelledby=\"code\"").unwrap()..];
        let code = &code[..code.find("</section>").unwrap()];
        let html = code.find("<code id=\"code-html\">").unwrap();
        let details = code.find("<details class=\"htmlout\">").unwrap();
        let canvas = code.find("<h3>WebGPU canvas</h3>").unwrap();
        assert!(html < details && details < canvas, "{}", view.family);
        assert_eq!(code.matches("<details").count(), 1);
        let inside = &code[details..details + code[details..].find("</details>").unwrap()];
        assert!(
            inside.contains("<summary>HTML output</summary>"),
            "{inside}"
        );
        assert!(inside.contains("<pre class=\"code\" tabindex=\"0\"><code id=\"code-markup\">"));
        assert!(inside.contains("data-copy=\"#code-markup\" disabled>"));
        assert!(inside.contains("<span>Copy HTML</span>"));
    }
}
