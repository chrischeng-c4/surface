//! Acceptance tests of the story template (issue 489), on the built pages.

use std::collections::{BTreeMap, BTreeSet};

use surface_docs_site::{
    coverage::{Coverage, JSON},
    pages::{self, Build},
};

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

fn page<'a>(site: &'a BTreeMap<String, String>, path: &str) -> &'a str {
    site.get(path)
        .unwrap_or_else(|| panic!("the site has no {path}"))
}

/// The live part of a page: everything before the inert templates.
fn live(html: &str) -> &str {
    html.split("<template").next().unwrap()
}

fn section<'a>(html: &'a str, id: &str) -> &'a str {
    let start = html
        .find(&format!("aria-labelledby=\"{id}\""))
        .unwrap_or_else(|| panic!("no section {id}"));
    let part = &html[start..];
    &part[..part.find("</section>").expect("a closed section")]
}

/// The first cell of each body row of the first table in `html`.
fn first_cells(html: &str) -> Vec<String> {
    let body = &html[html.find("<tbody>").expect("a table body")..];
    let body = &body[..body.find("</tbody>").unwrap()];
    body.split("<tr>")
        .skip(1)
        .map(|row| {
            let cell = &row[row.find('>').unwrap() + 1..];
            let cell = &cell[..cell.find("</td>").unwrap()];
            cell.replace("<strong>", "").replace("</strong>", "")
        })
        .collect()
}

#[test]
fn the_checkbox_page_comes_from_its_story() {
    let site = site();
    let page = page(&site, "components/checkbox.html");
    assert!(page.contains("<h1>Checkbox</h1>"));
    assert!(page.contains("A checkbox selects one or more options, or shows a mixed state."));
    assert!(!page.contains("The demo for this family is not built yet."));
    let try_it = section(page, "try");
    for label in [
        "Value",
        "Error",
        "Supporting text",
        "Disabled",
        "Density",
        "Theme",
    ] {
        assert!(
            try_it.contains(&format!(">{label}</span>"))
                || try_it.contains(&format!(">{label}<span")),
            "{label}"
        );
    }
    assert_eq!(try_it.matches("HTML only").count(), 1);
    assert!(try_it.contains("<canvas"));
    assert!(try_it.contains("<surface-checkbox"));
    let states = section(page, "states");
    for name in ["Unchecked", "Checked", "Mixed", "Error", "Disabled"] {
        assert!(states.contains(&format!(">{name}</span>")), "{name}");
    }
    assert!(states.contains("Accept the terms to continue"));
    assert!(
        section(page, "sizes").contains("<td>Row floor with density</td><td class=\"n\">28</td>")
    );
    let mut ids = BTreeSet::new();
    for part in live(page).split(" id=\"").skip(1) {
        let id = part.split('"').next().unwrap();
        assert!(ids.insert(id), "two elements have the id {id}");
    }
}

#[test]
fn the_checkbox_code_file_holds_every_combination() {
    let site = site();
    let data: serde_json::Value =
        serde_json::from_str(page(&site, "assets/checkbox-code.json")).unwrap();
    // Value 3, error 2, supporting text 2, disabled 2, density 4, theme 2.
    let mut data = data.as_object().unwrap().clone();
    data.remove("html");
    assert_eq!(data.len(), 192);
    let all: Vec<(&str, &str)> = data
        .values()
        .map(|entry| {
            (
                entry["html"].as_str().unwrap(),
                entry["canvas"].as_str().unwrap(),
            )
        })
        .collect();
    assert!(all
        .iter()
        .all(|(h, c)| !h.contains("//@") && !c.contains("//@")));
    // The canvas option takes the ID of visible supporting text, not its text.
    assert!(all
        .iter()
        .any(|(_, c)| c.contains("options.error_description = Some(\"terms-error\");")));
    assert!(all
        .iter()
        .all(|(_, c)| !c.contains("Some(\"Accept the terms")));
    assert!(all
        .iter()
        .any(|(h, _)| h.contains(".supporting_text(\"Required to continue\")")));
}

#[test]
fn the_option_tables_come_from_the_source() {
    let site = site();
    let checkbox = first_cells(section(page(&site, "components/checkbox.html"), "opts"));
    assert_eq!(
        checkbox,
        [
            "id",
            "label",
            "name",
            "value",
            "disabled",
            "error",
            "error_description",
            "direction",
            "text_scale",
            "state",
            "required",
            "supporting_text",
            "on_change",
            "density",
            "data_attrs",
            "live_checked",
            "live_disabled",
            "checked",
            "indeterminate",
            "data",
        ]
    );
    let button = section(page(&site, "components/buttons.html"), "opts");
    assert_eq!(first_cells(button).len(), 20);
    // A doc comment of the source, and a note of the docs.
    assert!(button.contains("Toggle state"));
    assert!(button.contains("Must contain the visible label"));
}

#[test]
fn other_builders_take_the_same_option_types() {
    let site = site();
    let button = first_cells(section(page(&site, "components/buttons.html"), "others"));
    for name in ["baseline_button", "button_with_target_density"] {
        assert!(button.iter().any(|cell| cell == name), "{name}: {button:?}");
    }
    assert!(!button.iter().any(|cell| cell == "button_with_options"));
    let checkbox = first_cells(section(page(&site, "components/checkbox.html"), "others"));
    assert_eq!(checkbox, ["checkbox_with_options_and_display_contrast"]);
}

#[test]
fn usage_and_accessibility_come_from_the_docs() {
    let site = site();
    for (path, doc, text) in [
        (
            "components/buttons.html",
            "docs/material-web/button.md",
            "The crate adds no key handling.",
        ),
        (
            "components/checkbox.html",
            "docs/material-web/checkbox.md",
            "Indeterminate state emits",
        ),
    ] {
        let part = section(page(&site, path), "usage");
        assert!(part.contains("<h3>Usage</h3>"), "{path}");
        assert!(part.contains("<h3>Accessibility</h3>"), "{path}");
        assert!(part.contains(doc), "{path}");
        assert!(part.contains(text), "{path}");
        assert!(part.contains("HTML only"), "{path}");
    }
}

#[test]
fn the_navigation_lists_the_families_with_a_demo() {
    let site = site();
    for (path, summary) in [
        ("index.html", "Demos"),
        ("components/badges.html", "Demos"),
        ("components/buttons.html", "Buttons"),
        ("components/checkbox.html", "Checkbox"),
    ] {
        let html = page(&site, path);
        let nav = &html[html.find("<nav").unwrap()..html.find("</nav>").unwrap()];
        assert!(nav.contains("<details class=\"demos\">"), "{path}");
        assert!(nav.contains(&format!(">{summary}</summary>")), "{path}");
        for link in ["buttons.html", "checkbox.html"] {
            assert!(nav.contains(link), "{path}: {link}");
        }
        assert!(!nav.contains("badges.html"), "{path}");
    }
}
