//! The HTML pages and the text assets of the site.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use surface_material_html::{
    escape_html, render_node, ButtonAction, ButtonAppearance, ButtonOptions, Plain, SubmitAction,
    COMBINED_CSS, ELEMENTS_JS,
};
use surface_material_tokens::components::button as tokens;

use crate::controls::{Controls, DENSITIES, SHAPES, SIZES, VARIANTS};
use crate::coverage::{Coverage, Record};
use crate::families::{Family, FAMILIES, GROUPS};
use crate::samples;

/// URL of the wasm-bindgen module, relative to the site root.
pub struct Build<'a> {
    pub script: &'a str,
}

const REPO: &str = "https://github.com/chrischeng-c4/surface";
const SITE_CSS: &str = include_str!("../assets/site.css");
const SITE_JS: &str = include_str!("../assets/site.js");
const CARGO_SAMPLE: &str = include_str!("../samples/desktop.Cargo.toml");
const BUTTON: &str = "buttons";

/// Every file that the generator writes, by path relative to the site root.
pub fn render(coverage: &Coverage, build: &Build<'_>) -> Result<BTreeMap<String, String>, String> {
    let families = families(coverage)?;
    let mut site = BTreeMap::new();
    let mut add = |path: &str, text: String| site.insert(path.to_owned(), text);
    add("assets/surface-material.css", COMBINED_CSS.to_owned());
    add("assets/surface-elements.js", ELEMENTS_JS.to_owned());
    add("assets/site.css", SITE_CSS.to_owned());
    add("assets/site.js", SITE_JS.to_owned());
    add("assets/button-code.json", button_code());
    add("index.html", home(build));
    add("components/index.html", overview(coverage, &families));
    for (family, record) in &families {
        let html = if family.id == BUTTON {
            button_page(record, build)
        } else {
            empty_page(family, record)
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

fn button_code() -> String {
    let mut out = String::from("{\n");
    for controls in Controls::all() {
        let entry = serde_json::json!({
            "html": samples::html(controls),
            "canvas": samples::canvas(controls),
        });
        writeln!(out, "{}:{entry},", serde_json::Value::from(controls.key())).unwrap();
    }
    out.truncate(out.len() - 2);
    out.push_str("\n}\n");
    out
}

/// The shell of a page. `root` leads from the page to the site root.
fn shell(root: &str, current: &str, title: &str, main: &str, sources: &[&str]) -> String {
    let nav: String = [
        ("home", "index.html", "Home"),
        ("components", "components/index.html", "Components"),
        ("button", "components/buttons.html", "Button"),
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

fn copy_button(id: &str, target: &str) -> String {
    format!("<button class=\"copy\" type=\"button\" id=\"{id}\" data-copy=\"#{target}\" disabled><svg width=\"16\" height=\"16\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><rect x=\"9\" y=\"9\" width=\"12\" height=\"12\" rx=\"2\"/><path d=\"M5 15V5a2 2 0 0 1 2-2h10\"/></svg><span>Copy</span></button>")
}

/// A canvas with its two fallbacks.
fn gpu_pane(id: &str, class: &str, wasm: &str, label: &str) -> String {
    format!(
        r#"<div class="gpu {class}" id="{id}" data-gpu="loading" data-wasm="{wasm}">
<canvas id="{canvas}" aria-label="{label}"></canvas>
<div class="nogpu" id="no-webgpu-{canvas}" role="status" hidden><svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" style="flex:none"><path d="M10.3 3.9L2.4 18a2 2 0 0 0 1.7 3h15.8a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z"/><path d="M12 9v4"/><path d="M12 17h.01"/></svg><div><strong>WebGPU is not available</strong><p>WebGPU is unavailable. Use a browser with WebGPU on HTTPS or localhost.</p><p>The HTML version and the rest of this page work.</p></div></div>
<noscript><style>#{canvas}{{display:none}}</style><p class="noscript">JavaScript is off, so there is no canvas and the controls do nothing. The HTML version works.</p></noscript>
</div>"#,
        canvas = if id == "gpu-pane" {
            "gpu-canvas"
        } else {
            "home-canvas"
        },
    )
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
<a class="card go" href="components/buttons.html"><h3>Button</h3><p>The HTML and WebGPU versions side by side. Variants, sizes, density and the Rust code for both.</p><span class="more">Open the Button page</span></a>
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
        copy = copy_button("copy-toml", "toml"),
        toml = escape_html(CARGO_SAMPLE),
        count = FAMILIES.len(),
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

fn controls_html() -> String {
    let default = Controls::default();
    let option = |control: &str, value: &str, index: usize, label: &str, on: bool| {
        format!("<button type=\"button\" class=\"opt\" data-control=\"{control}\" data-value=\"{value}\" data-index=\"{index}\" aria-pressed=\"{on}\" disabled>{label}</button>")
    };
    let group = |id: &str, label: &str, options: String| {
        format!("<div class=\"cg\"><span class=\"tl\" id=\"c-{id}\">{label}</span><div class=\"seg\" role=\"group\" aria-labelledby=\"c-{id}\">{options}</div></div>")
    };
    let mut out = group(
        "variant",
        "Variant",
        VARIANTS
            .iter()
            .enumerate()
            .map(|(i, v)| option("variant", v.1, i, v.2, i == default.variant))
            .collect(),
    );
    out += &group(
        "size",
        "Size",
        SIZES
            .iter()
            .enumerate()
            .map(|(i, v)| option("size", v.1, i, v.2, i == default.size))
            .collect(),
    );
    out += &group(
        "shape",
        "Shape",
        SHAPES
            .iter()
            .enumerate()
            .map(|(i, v)| option("shape", v.1, i, v.2, i == default.shape))
            .collect(),
    );
    out += &group(
        "density",
        "Density",
        DENSITIES
            .iter()
            .enumerate()
            .map(|(i, v)| option("density", v.1, i, v.1, i == default.density))
            .collect(),
    );
    out += &group(
        "theme",
        "Theme",
        option("theme", "light", 0, "Light", true) + &option("theme", "dark", 1, "Dark", false),
    );
    out += &group(
        "disabled",
        "Disabled",
        option("disabled", "toggle", 0, "Disabled", false),
    );
    out
}

/// Expressive sizes from the token source.
fn size_rows() -> String {
    let rows = [
        (tokens::EXTRA_SMALL, "Label Large"),
        (tokens::SMALL, "Label Large"),
        (tokens::MEDIUM, "Title Medium"),
        (tokens::LARGE, "Headline Small"),
        (tokens::EXTRA_LARGE, "Headline Large"),
    ];
    rows.iter()
        .zip(SIZES)
        .enumerate()
        .map(|(i, ((size, type_name), (_, id, name)))| {
            let current = i == Controls::default().size;
            let floor = (size.min_height - 12.).max(tokens::MIN_VISUAL_HEIGHT);
            let numbers: String = [
                size.min_height,
                floor,
                size.side_padding,
                size.icon_size,
                size.gap,
                size.square_corner,
                size.pressed_corner,
                size.border_width,
            ]
            .iter()
            .map(|n| format!("<span role=\"cell\" class=\"n\">{n}</span>"))
            .collect();
            format!(
                "<div class=\"gr{}\" role=\"row\" data-size=\"{id}\"><span role=\"cell\">{name}<span class=\"mark\">{}</span></span>{numbers}<span role=\"cell\">{type_name}</span></div>",
                if current { " cur" } else { "" },
                if current { " (current)" } else { "" },
            )
        })
        .collect()
}

/// The States cards: state, name, class that forces its look, and note.
const STATES: [(&str, &str, &str, &str); 5] = [
    ("enabled", "Enabled", "", "Resting look."),
    (
        "hover",
        "Hover",
        "is-hover",
        "State layer 8%. Elevated and Tonal add a shadow level.",
    ),
    (
        "focus",
        "Focus",
        "is-focus",
        "State layer 10% and a 3 px ring with a 2 px gap.",
    ),
    (
        "pressed",
        "Pressed",
        "sm-button--pressing",
        "State layer 10%. The corner shrinks to the pressed corner.",
    ),
    (
        "disabled",
        "Disabled",
        "",
        "Container On Surface at 10%. Label at 38%. No shadow.",
    ),
];

/// Pictures of five states of the default button. The page script remakes
/// them from the templates when a control changes.
fn state_cards() -> String {
    STATES
        .iter()
        .filter_map(|(state, name, class, note)| {
            let controls = Controls {
                disabled: *state == "disabled",
                ..Controls::default()
            };
            let button = render_node(&samples::html_node(controls)?)
                .replace(" id=\"save\"", &format!(" id=\"save-{state}\" tabindex=\"-1\""))
                .replace(" sm-button--round\"", &format!(" sm-button--round {class}\""));
            Some(format!(
                "<div class=\"stc\" data-state=\"{state}\" data-class=\"{class}\"><span class=\"stl\">{name}</span><div class=\"stp\">{button}</div><span class=\"sted\">{note}</span></div>"
            ))
        })
        .collect()
}

/// One inert preview for each variant, size, shape and disabled value.
fn templates() -> String {
    Controls::all()
        .filter(|c| c.density == 0 && !c.dark)
        .filter_map(|c| {
            let node = samples::html_node(c)?;
            Some(format!(
                "<template data-preview=\"{}\">{}</template>\n",
                c.preview_key(),
                render_node(&node)
            ))
        })
        .collect()
}

fn button_page(record: &Record, build: &Build<'_>) -> String {
    let default = Controls::default();
    let family = FAMILIES
        .iter()
        .find(|f| f.id == BUTTON)
        .expect("in the table");
    let head = family_head(
        family,
        record,
        "Button",
        "A button runs one action: it submits a form, follows a link or calls a handler.",
    );
    let preview = samples::html_node(default)
        .map(|node| render_node(&node))
        .unwrap_or_default();
    let body = include_str!("../assets/button.html");
    let main = head
        + &body
            .replace("{controls}", &controls_html())
            .replace("{preview}", &preview)
            .replace("{states}", &state_cards())
            .replace(
                "{pane}",
                &gpu_pane(
                    "gpu-pane",
                    "",
                    &format!("../{}", build.script),
                    "A live Save button, with an enabled and a disabled Save button below it",
                ),
            )
            .replace("{copy_html}", &copy_button("copy-html", "code-html"))
            .replace("{copy_canvas}", &copy_button("copy-canvas", "code-canvas"))
            .replace("{html_code}", &escape_html(samples::html(default)))
            .replace("{canvas_code}", &escape_html(samples::canvas(default)))
            .replace("{size_rows}", &size_rows())
        + &templates();
    shell(
        "../",
        "button",
        "Button",
        &main,
        &[
            "docs/material-web/button.md",
            "crates/surface-material/src/button.rs",
            "crates/surface-material-html/src/button.rs",
            "crates/surface-material-html/assets/css/button.css",
            "docs/md3-ux-contract.md",
            "docs/material-coverage.json",
        ],
    )
}
