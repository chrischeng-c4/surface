//! What the six pages of batch 2 (issue 610) share with the template: the
//! rules are in "Batch 2 pages" of `docs/docs-site.md`.

use std::collections::{BTreeMap, BTreeSet};

use surface_docs_site::{
    coverage::{Coverage, JSON},
    demos::DEMOS,
    pages::{self, Build},
};

const FAMILIES: [&str; 6] = [
    "icon-buttons",
    "radio-button",
    "select",
    "lists",
    "cards",
    "progress-indicators",
];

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

fn page<'a>(site: &'a BTreeMap<String, String>, family: &str) -> &'a str {
    &site[&format!("components/{family}.html")]
}

fn section<'a>(html: &'a str, id: &str) -> &'a str {
    let start = html
        .find(&format!("aria-labelledby=\"{id}\""))
        .unwrap_or_else(|| panic!("no section {id}"));
    let part = &html[start..];
    &part[..part.find("</section>").expect("a closed section")]
}

/// The `name` of each radio input in `html`.
fn radio_names(html: &str) -> BTreeSet<&str> {
    html.split("<input ")
        .skip(1)
        .map(|part| part.split('>').next().unwrap())
        .filter(|tag| tag.contains("type=\"radio\""))
        .map(|tag| {
            let tag = tag.split_once("name=\"").expect("a radio has a name").1;
            tag.split('"').next().unwrap()
        })
        .collect()
}

#[test]
fn each_family_of_the_batch_has_a_demo_with_both_forms() {
    for family in FAMILIES {
        let demo = DEMOS
            .iter()
            .find(|demo| demo.story.family == family)
            .unwrap_or_else(|| panic!("no demo of {family}"));
        assert!(!demo.html.is_empty() && !demo.canvas.is_empty(), "{family}");
        let site = site();
        let page = page(&site, family);
        assert!(
            !page.contains("The demo for this family is not built yet."),
            "{family}"
        );
        for id in ["try", "states", "code", "sizes", "usage", "opts"] {
            section(page, id);
        }
        assert!(page.contains("id=\"code-markup\""), "{family}");
        assert_eq!(page.matches("<canvas").count(), 1, "{family}");
    }
}

/// Radio inputs with one name outside a form are one group, so only one card
/// could be checked.
#[test]
fn the_radios_of_each_state_card_are_a_group_of_their_own() {
    let site = site();
    let page = page(&site, "radio-button");
    let mut seen: BTreeSet<&str> = radio_names(section(page, "try"));
    assert!(!seen.is_empty());
    let cards: Vec<&str> = section(page, "states")
        .split("<div class=\"stc\"")
        .skip(1)
        .collect();
    assert_eq!(cards.len(), 5);
    for card in cards {
        let names = radio_names(card);
        assert_eq!(names.len(), 1, "{card}");
        for name in names {
            assert!(seen.insert(name), "two groups have the name {name}");
        }
    }
}

#[test]
fn the_code_part_names_every_builder_that_the_base_file_calls() {
    let site = site();
    let page = page(&site, "radio-button");
    let code = section(page, "code");
    let others = section(page, "others");
    for name in ["radio_group_with_options", "radio_with_options"] {
        assert!(code.contains(&format!("<span class=\"mono\">{name}</span>")));
        assert!(
            !others.contains(&format!("<strong>{name}</strong>")),
            "{name} is shown, so it is no other builder"
        );
    }
    assert!(others.contains("<strong>radio</strong>"));
}
