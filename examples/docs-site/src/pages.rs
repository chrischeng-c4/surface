//! The HTML pages and the text assets of the site.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use surface_material_html::{
    escape_html, render_node, ButtonAction, ButtonAppearance, ButtonOptions, Plain, SubmitAction,
    COMBINED_CSS, ELEMENTS_JS,
};

use crate::coverage::{Coverage, Record};
use crate::demos::DEMOS;
use crate::families::{Family, FAMILIES, GROUPS};
use crate::story::Form;
use crate::template::{self, gpu_pane, Demo, Selection};

/// URL of the wasm-bindgen module, relative to the site root.
pub struct Build<'a> {
    pub script: &'a str,
}

pub const REPO: &str = "https://github.com/chrischeng-c4/surface";
const SITE_CSS: &str = include_str!("../assets/site.css");
const SITE_JS: &str = include_str!("../assets/site.js");
const CARGO_SAMPLE: &str = include_str!("../samples/desktop.Cargo.toml");

fn demo(family: &str) -> Option<&'static Demo> {
    DEMOS.iter().find(|demo| demo.story.family == family)
}

/// Every file that the generator writes, by path relative to the site root.
pub fn render(coverage: &Coverage, build: &Build<'_>) -> Result<BTreeMap<String, String>, String> {
    let families = families(coverage)?;
    let mut site = BTreeMap::new();
    let mut add = |path: &str, text: String| site.insert(path.to_owned(), text);
    add("assets/surface-material.css", COMBINED_CSS.to_owned());
    add("assets/surface-elements.js", ELEMENTS_JS.to_owned());
    let css: String = DEMOS.iter().map(|demo| demo.text.css).collect();
    add("assets/site.css", format!("{SITE_CSS}{css}"));
    add("assets/site.js", SITE_JS.to_owned());
    for demo in &DEMOS {
        let path = format!("assets/{}-code.json", demo.story.family);
        add(&path, code_file(demo));
    }
    add("index.html", home(build));
    add("components/index.html", overview(coverage, &families));
    for (family, record) in &families {
        let html = match demo(family.id) {
            Some(demo) => component_page(family, record, demo, build),
            None => empty_page(family, record),
        };
        add(&format!("components/{}.html", family.id), html);
    }
    Ok(site)
}

/// Each record with its table entry. A difference between the two lists is
/// an error, so that no family is without a page.
fn families(coverage: &Coverage) -> Result<Vec<(&'static Family, &Record)>, String> {
    if let Some(family) = FAMILIES
        .iter()
        .find(|family| !coverage.families.iter().any(|r| r.id == family.id))
    {
        return Err(format!("`{}` is not in the coverage file", family.id));
    }
    let find = |record: &Record| {
        FAMILIES
            .iter()
            .find(|family| family.id == record.id)
            .ok_or_else(|| format!("`{}` has no entry in families.rs", record.id))
    };
    coverage
        .families
        .iter()
        .map(|record| Ok((find(record)?, record)))
        .collect()
}

/// The code of each combination, and the line below the previews.
fn code_file(demo: &Demo) -> String {
    let story = demo.story;
    let mut out = String::from("{\n");
    for selection in Selection::all(story) {
        let mut entry = serde_json::Map::new();
        if story.forms.has(Form::Html) {
            entry.insert("html".into(), demo.html[selection.html_index(story)].into());
        }
        if story.forms.has(Form::Canvas) {
            entry.insert(
                "canvas".into(),
                demo.canvas[selection.canvas_index(story)].into(),
            );
        }
        if let Some(facts) = demo.text.facts {
            entry.insert("facts".into(), facts(&selection).text.into());
        }
        writeln!(
            out,
            "{}:{},",
            serde_json::Value::from(selection.key()),
            serde_json::Value::Object(entry)
        )
        .unwrap();
    }
    // The HTML output view: one text for each set of values and density. The
    // theme is not in the markup.
    let views: serde_json::Map<String, serde_json::Value> = Selection::all(story)
        .iter()
        .filter(|selection| !selection.dark)
        .filter_map(|selection| {
            let key = format!("{}|{}", selection.preview_key(), selection.density);
            Some((key, demo.html_view(selection)?.into()))
        })
        .collect();
    if !views.is_empty() {
        writeln!(out, "\"html\":{},", serde_json::Value::Object(views)).unwrap();
    }
    out.truncate(out.len() - 2);
    out.push_str("\n}\n");
    out
}

/// The families with a demo, in groups, in a menu that works without a script.
fn menu(root: &str, current: &str) -> String {
    let groups: String = GROUPS
        .iter()
        .filter_map(|group| {
            let links: String = FAMILIES
                .iter()
                .filter(|family| family.group == group.id && demo(family.id).is_some())
                .map(|family| {
                    let mark = if family.id == current {
                        " aria-current=\"page\""
                    } else {
                        ""
                    };
                    format!(
                        "<li><a href=\"{root}components/{}.html\"{mark}>{}</a></li>",
                        family.id, family.name
                    )
                })
                .collect();
            (!links.is_empty()).then(|| {
                format!(
                    "<div class=\"mg\"><span class=\"mgh\">{}</span><ul>{links}</ul></div>",
                    escape_html(group.name)
                )
            })
        })
        .collect();
    let shown = FAMILIES
        .iter()
        .find(|family| family.id == current && demo(family.id).is_some());
    let (label, mark) = match shown {
        Some(family) => (family.name, " aria-current=\"page\""),
        None => ("Demos", ""),
    };
    format!(
        "<details class=\"demos\"><summary{mark}>{label}</summary><div class=\"menu\"><p class=\"mnote\">Components with a demo</p>{groups}</div></details>"
    )
}

/// The shell of a page. `root` leads from the page to the site root.
fn shell(root: &str, current: &str, title: &str, main: &str, sources: &[&str]) -> String {
    let mut nav: String = [
        ("home", "index.html", "Home"),
        ("components", "components/index.html", "Components"),
    ]
    .iter()
    .map(|(id, path, label)| {
        let mark = if *id == current {
            " aria-current=\"page\""
        } else {
            ""
        };
        format!("<li><a href=\"{root}{path}\"{mark}>{label}</a></li>")
    })
    .collect();
    write!(nav, "<li>{}</li>", menu(root, current)).unwrap();
    let sources: String = sources
        .iter()
        .map(|s| format!("<code>{s}</code>"))
        .collect();
    format!(
        r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title} · Surface docs</title>
<link rel="icon" href="data:,">
<link rel="stylesheet" href="{root}assets/surface-material.css">
<link rel="stylesheet" href="{root}assets/site.css">
<script type="module" src="{root}assets/site.js"></script>
</head>
<body>
<header class="topbar"><div class="topbar-in"><a class="brand" href="{root}index.html" aria-label="Surface docs, home"><svg width="28" height="28" viewBox="0 0 28 28" fill="none" aria-hidden="true"><rect x="1" y="1" width="26" height="26" rx="8" fill="#594478"/><rect x="6" y="14" width="16" height="8" rx="4" fill="#fff" fill-opacity=".55"/><rect x="6" y="6" width="16" height="10" rx="5" fill="#fff"/></svg><span>Surface</span><span class="brand-sub">Docs</span></a><nav aria-label="Main"><ul class="nav">{nav}</ul></nav></div></header>
<main class="board">
{main}
<footer class="foot"><span>Sources</span>{sources}<a href="{REPO}">Source on GitHub</a></footer>
</main>
</body>
</html>
"##
    )
}

fn chip(status: &str) -> String {
    let status = escape_html(status);
    format!("<span class=\"st st-{status}\"><span class=\"mk\"></span>{status}</span>")
}

fn home(build: &Build<'_>) -> String {
    let buttons: String = [
        ("filled", "Filled", ButtonAppearance::Filled),
        ("tonal", "Tonal", ButtonAppearance::Tonal),
        ("outlined", "Outlined", ButtonAppearance::Outlined),
    ]
    .into_iter()
    .filter_map(|(id, label, appearance)| {
        surface_material_html::button::<Plain>(
            ButtonOptions::new(id, label, ButtonAction::Submit(SubmitAction::new()))
                .appearance(appearance),
        )
    })
    .map(|node| render_node(&node))
    .collect();
    let groups: String = GROUPS
        .iter()
        .map(|group| {
            let count = FAMILIES.iter().filter(|f| f.group == group.id).count();
            format!(
                "<li><a class=\"grp\" href=\"components/index.html#g-{}\">{} <span class=\"grp-n\">{count}</span></a></li>",
                group.id,
                escape_html(group.name)
            )
        })
        .collect();
    let tags = |names: &[&str]| -> String {
        names
            .iter()
            .map(|name| format!("<span class=\"tag mono\">{name}</span>"))
            .collect()
    };
    let crates = [
        (
            "Desktop GPU app",
            &["surface", "surface-app", "surface-material", "surface-platform", "surface-wgpu"][..],
            "bundled-fonts is on by default on surface-platform; set default-features = false if you register your own fonts. Optional macos-accessibility enables the macOS AccessKit bridge; optional devtools enables the DevTools bridge.",
        ),
        (
            "Web Track 1: SSR HTML + Light-DOM Web Components",
            &["surface-material-tokens", "surface-material-html"][..],
            "Zero WASM, zero Shadow DOM. Renders semantic HTML, @layer surface-material CSS, and surface-elements.js.",
        ),
        (
            "Web Track 2: WASM + WebGPU canvas",
            &["surface", "surface-app", "surface-material", "surface-platform", "surface-wgpu"][..],
            "Requires wasm32-unknown-unknown and wasm-bindgen = \"=0.2.130\".",
        ),
        (
            "Semantic core / layout only",
            &["surface", "ui-runtime"][..],
            "No wgpu, winit, or platform dependency.",
        ),
    ];
    let crates: String = crates
        .iter()
        .map(|(title, names, text)| {
            format!(
                "<article class=\"card\"><h3>{title}</h3><div class=\"row\" style=\"gap:6px;margin:0 0 10px\">{}</div><p>{}</p></article>",
                tags(names),
                escape_html(text)
            )
        })
        .collect();
    let main = format!(
        r##"<header class="board-head">
<h1>Surface</h1>
<p class="lede">A Rust app framework built around UI = f(state) and a small semantic MicroDOM. One application supplies the state, messages, and view. The same GPU renderer paints it in a native window or a browser canvas.</p>
<p class="lede" style="margin-top:8px">It includes a Material 3-inspired component set, not the full Material component specification.</p>
<div class="row" style="margin-top:22px"><a class="btn-link primary" href="components/index.html">Browse components</a><a class="btn-link plain" href="#add">Add the crates</a></div>
</header>

<section class="sec" aria-labelledby="forms">
<div class="sec-head"><h2 id="forms">One component, two forms</h2><p>Same names and the same Material values. Both read one token source.</p></div>
<div class="grid2">
<article class="card"><h3>HTML</h3><div class="row" style="gap:6px;margin:0 0 10px">{html_tag}</div>
<p>Semantic Light-DOM HTML components. Zero WASM, zero Shadow DOM. Pages work from server HTML alone, with JavaScript off.</p>
<div class="m3 stage" style="background:var(--md-sys-color-surface);justify-content:flex-start">{buttons}</div>
<p class="cap">Three of the five appearances, as the HTML builder writes them.</p></article>
<article class="card"><h3>WebGPU canvas</h3><div class="row" style="gap:6px;margin:0 0 10px">{canvas_tag}</div>
<p>Components that paint on a GPU canvas. The same renderer draws a native window or a browser canvas through WASM and WebGPU.</p>
<div class="m3 stage" style="background:var(--md-sys-color-surface)">{pane}</div>
<p class="cap">The same three appearances, drawn by the canvas components.</p></article>
</div>
</section>

<section class="sec" aria-labelledby="add">
<div class="sec-head"><h2 id="add">Add the crates</h2><p>Not published on crates.io yet. Depend on them by Git revision or tag.</p></div>
<div class="grid2">{crates}</div>
<div class="card" style="margin-top:16px">
<div class="codehead"><h3>Example Cargo.toml (desktop app)</h3>{copy}</div>
<pre class="code"><code id="toml">{toml}</code></pre>
<p class="cap">Pin every Surface crate in your workspace to the exact same Git rev.</p>
</div>
<div class="grid3" style="margin-top:16px">
<article class="card"><h3>Tested toolchain</h3><p>Rust 1.96.1 via rustup. No rust-version MSRV is enforced yet.</p></article>
<article class="card"><h3>Native pins</h3><p class="mono" style="font-size:14px"><span style="display:block">wgpu = "24.0.5"</span><span style="display:block">winit = "0.30.13"</span><span style="display:block">taffy = "0.7.7"</span></p><p>Match these if you also depend on wgpu or winit directly.</p></article>
<article class="card"><h3>WebAssembly pin</h3><p class="mono" style="font-size:14px">wasm-bindgen = "=0.2.130"</p><p>Host web frameworks that embed a Surface canvas must pin the same exact version.</p></article>
</div>
</section>

<section class="sec" aria-labelledby="comps">
<div class="sec-head"><h2 id="comps">Components</h2><p>{count} Material 3 families. The status of each track comes from the coverage record.</p></div>
<div class="grid2">
<a class="card go" href="components/index.html"><h3>Component overview</h3><p>Every family in six groups, with the status of the canvas native, canvas web and HTML tracks.</p><span class="more">Open the overview</span></a>
<a class="card go" href="components/{featured}.html"><h3>Button</h3><p>The HTML and WebGPU versions side by side. Variants, sizes, density and the Rust code for both.</p><span class="more">Open the Button page</span></a>
</div>
<ul class="grps" aria-label="Component groups">{groups}</ul>
</section>"##,
        html_tag = tags(&["surface-material-html"]),
        canvas_tag = tags(&["surface-material"]),
        pane = gpu_pane(
            "home-gpu",
            "home-gpu",
            build.script,
            "Filled, Tonal and Outlined buttons drawn on a canvas",
        ),
        copy = template::copy_button("copy-toml", "toml"),
        toml = escape_html(CARGO_SAMPLE),
        count = FAMILIES.len(),
        featured = crate::families::FEATURED,
    );
    shell(
        "",
        "home",
        "Home",
        &main,
        &[
            "README.md",
            "docs/consuming.md",
            "docs/material-web.md",
            "docs/material-coverage.json",
        ],
    )
}

const ORDER: [&str; 4] = ["complete", "partial", "declared", "none"];

fn overview(coverage: &Coverage, families: &[(&Family, &Record)]) -> String {
    let all: Vec<&str> = families
        .iter()
        .flat_map(|(_, record)| record.statuses().map(|(_, status)| status))
        .collect();
    let with = |status: &str| {
        families
            .iter()
            .filter(|(_, r)| r.statuses().iter().any(|(_, s)| *s == status))
            .count()
    };
    let parts: Vec<String> = ORDER
        .iter()
        .map(|status| (status, all.iter().filter(|s| s == &status).count()))
        .filter(|(_, count)| *count > 0)
        .map(|(status, count)| format!("{count} {status}"))
        .collect();
    let legend: String = ORDER
        .iter()
        .filter_map(|status| Some((status, coverage.statuses.get(*status)?)))
        .map(|(status, text)| {
            format!(
                "<li>{}<span class=\"lg-t\">{}</span></li>",
                chip(status),
                escape_html(text)
            )
        })
        .collect();
    let filter = |id: &str, label: &str, count: usize| {
        format!(
            "<button type=\"button\" class=\"opt\" data-filter=\"{id}\" aria-pressed=\"{}\" disabled>{label} <span class=\"cnt\">{count}</span></button>",
            id == "all"
        )
    };
    let mut filters = filter("all", "Any", families.len());
    for (status, label) in ORDER
        .iter()
        .zip(["Complete", "Partial", "Declared", "None"])
    {
        if with(status) > 0 {
            filters.push_str(&filter(status, label, with(status)));
        }
    }
    let mut groups = String::new();
    for group in GROUPS {
        // The order of the table, which is the order of the board.
        let rows: Vec<_> = FAMILIES
            .iter()
            .filter(|family| family.group == group.id)
            .filter_map(|family| families.iter().find(|(other, _)| other.id == family.id))
            .collect();
        let items: String = rows
            .iter()
            .map(|(family, record)| {
                let tracks: String = record
                    .statuses()
                    .iter()
                    .map(|(label, status)| {
                        format!(
                            "<span class=\"trk\"><span class=\"trk-l\">{label}</span>{}</span>",
                            chip(status)
                        )
                    })
                    .collect();
                let statuses: Vec<_> = record.statuses().map(|(_, s)| escape_html(s)).into();
                format!(
                    "<li class=\"fam\" data-name=\"{} {}\" data-status=\"{}\"><span class=\"fn\"><a href=\"{}.html\">{}</a></span>{tracks}</li>",
                    family.name.to_lowercase(),
                    family.id,
                    statuses.join(" "),
                    family.id,
                    family.name,
                )
            })
            .collect();
        write!(
            groups,
            r#"<section class="grp-sec" aria-labelledby="g-{id}">
<div class="sec-head" style="margin-top:28px"><h3 id="g-{id}" class="grp-h">{name} <span class="gn"><span class="gn-shown">{count}</span> of {count}</span></h3><p class="mono" style="font-size:12.5px;overflow-wrap:anywhere">crates/surface-material-tokens/src/components/{id}.rs</p></div>
<div class="card list">
<div class="fam head" aria-hidden="true"><span>Family</span><span>Canvas, native</span><span>Canvas, web</span><span>HTML</span></div>
<ul class="fams">{items}</ul>
</div>
</section>"#,
            id = group.id,
            name = escape_html(group.name),
            count = rows.len(),
        )
        .unwrap();
    }
    let not_run: String = coverage
        .not_run
        .iter()
        .map(|item| format!("<li>{}</li>", escape_html(item)))
        .collect();
    let main = format!(
        r#"<header class="board-head">
<h1>Components</h1>
<p class="lede">Material 3 families in Surface, with the status of three tracks for each: canvas native, canvas web and HTML. The statuses come from <span class="mono" style="font-size:.85em">docs/material-coverage.json</span>, inspected on {inspected}.</p>
<p class="lede" style="margin-top:8px">{count} families, {tracks} tracks: {parts}.</p>
</header>

<section class="sec" aria-labelledby="legend">
<div class="sec-head"><h2 id="legend">How to read the status</h2><p>Each status is written as text. The mark beside it is a second cue.</p></div>
<div class="grid2">
<article class="card"><h3>Statuses</h3><ul class="legend">{legend}</ul></article>
<article class="card"><h3>Tracks</h3>
<ul class="legend"><li><span class="tk">Canvas, native</span><span class="lg-t">The desktop window, painted by surface-material.</span></li><li><span class="tk">Canvas, web</span><span class="lg-t">The browser canvas, painted by surface-material through WASM and WebGPU.</span></li><li><span class="tk">HTML</span><span class="lg-t">Semantic Light-DOM HTML from surface-material-html.</span></li></ul>
<p class="cap" style="margin-top:12px">Groups follow the token files in <span class="mono">crates/surface-material-tokens/src/components/</span>. Each file lists the families of one group.</p></article>
</div>
</section>

<section class="sec" aria-labelledby="all">
<div class="sec-head"><h2 id="all">All families</h2></div>
<div class="tools card">
<div class="tool"><label class="tl" for="q">Search families</label><input id="q" class="search" type="search" placeholder="For example: tabs" autocomplete="off" disabled></div>
<div class="tool"><span class="tl" id="stl">Show families with a track that is</span>
<div class="seg" role="group" aria-labelledby="stl">{filters}</div></div>
<p class="cap" style="margin:0" role="status" aria-live="polite" id="shown">Showing {count} of {count} families.</p>
<noscript><p class="noscript">JavaScript is off, so search and filter do nothing. All families are listed below.</p></noscript>
</div>
<div class="card" id="no-match" style="margin-top:16px" hidden><h3>No family matches</h3><p>Clear the search or choose another status.</p></div>
{groups}
</section>

<section class="sec" aria-labelledby="notrun">
<div class="sec-head"><h2 id="notrun">What has not run</h2><p>From the same file. These checks did not run for any family.</p></div>
<div class="card"><ul class="plain">{not_run}</ul></div>
</section>"#,
        inspected = escape_html(&coverage.inspected),
        count = families.len(),
        tracks = all.len(),
        parts = parts.join(", "),
    );
    shell(
        "../",
        "components",
        "Components",
        &main,
        &[
            "docs/material-coverage.json",
            "crates/surface-material-tokens/src/components/*.rs",
            "docs/consuming.md",
        ],
    )
}

/// Crumbs, name and the status of each track.
fn family_head(family: &Family, record: &Record, name: &str, lede: &str) -> String {
    let group = GROUPS
        .iter()
        .find(|group| group.id == family.group)
        .map_or("", |group| group.name);
    let tracks: String = record
        .statuses()
        .iter()
        .map(|(label, status)| {
            format!(
                "<li><span class=\"tkl\">{label}</span>{}</li>",
                chip(status)
            )
        })
        .collect();
    format!(
        r#"<header class="board-head">
<p class="crumbs"><a href="index.html">Components</a> / {} / {name}</p>
<h1>{name}</h1>
<p class="lede">{lede}</p>
<ul class="trkrow" aria-label="Status of each track">{tracks}</ul>
</header>"#,
        escape_html(group)
    )
}

fn empty_page(family: &Family, record: &Record) -> String {
    let head = family_head(
        family,
        record,
        family.name,
        "The status of each track, from the coverage record.",
    );
    let main = format!(
        r#"{head}
<section class="sec"><div class="card"><p>The demo for this family is not built yet.</p>
<p><a href="{}">Material 3 specification</a></p></div></section>"#,
        escape_html(&record.spec)
    );
    shell(
        "../",
        "components",
        family.name,
        &main,
        &["docs/material-coverage.json"],
    )
}

fn component_page(family: &Family, record: &Record, demo: &Demo, build: &Build<'_>) -> String {
    let head = family_head(family, record, demo.text.title, demo.story.lede);
    let body = template::component(demo).replace("{wasm}", &format!("../{}", build.script));
    let mut sources: Vec<String> = Vec::new();
    let mut add = |path: String| {
        if !sources.contains(&path) {
            sources.push(path);
        }
    };
    if let Some(doc) = &demo.meta.doc {
        add(doc.path.to_owned());
    }
    for shown in demo.meta.shown {
        add(shown.file.to_owned());
    }
    for style in demo.meta.styles {
        add((*style).to_owned());
    }
    add(format!(
        "crates/surface-material-tokens/src/components/{}.rs",
        family.group
    ));
    add("docs/material-coverage.json".to_owned());
    let sources: Vec<&str> = sources.iter().map(String::as_str).collect();
    shell("../", family.id, demo.text.title, &(head + &body), &sources)
}
