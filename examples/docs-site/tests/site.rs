//! Acceptance tests of the docs site (issue 474).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use surface::{ExtendedDisplayList, TextMeasurer};
use surface_app::Event;
use surface_app::Runtime;
use surface_docs_site::{
    coverage::{Coverage, JSON},
    demos::buttons::ButtonScene,
    families::{FAMILIES, GROUPS},
    pages::{self, Build},
    scene::StoryApp,
    stories,
    template::Selection,
};
use surface_material_html::render_node;

/// The names that these tests used before the Button page came from a story.
/// Variant, size, shape and disabled are the four controls of the story.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Controls {
    variant: usize,
    size: usize,
    shape: usize,
    density: usize,
    dark: bool,
    disabled: bool,
}

impl Default for Controls {
    fn default() -> Self {
        let story = Selection::of(&stories::buttons::STORY);
        Self {
            variant: story.chosen(&stories::buttons::STORY, "variant"),
            size: story.chosen(&stories::buttons::STORY, "size"),
            shape: story.chosen(&stories::buttons::STORY, "shape"),
            density: story.density,
            dark: story.dark,
            disabled: story.chosen(&stories::buttons::STORY, "disabled") == 1,
        }
    }
}

impl Controls {
    fn selection(self) -> Selection {
        // In the order of the story; `a_sample_says_what_its_controls_say`
        // would fail on another order.
        let values = vec![
            self.variant,
            self.size,
            self.shape,
            usize::from(self.disabled),
        ];
        Selection::new(values, self.density, self.dark)
    }

    fn all() -> impl Iterator<Item = Self> {
        Selection::all(&stories::buttons::STORY)
            .into_iter()
            .map(|s| Self {
                variant: s.chosen(&stories::buttons::STORY, "variant"),
                size: s.chosen(&stories::buttons::STORY, "size"),
                shape: s.chosen(&stories::buttons::STORY, "shape"),
                density: s.density,
                dark: s.dark,
                disabled: s.chosen(&stories::buttons::STORY, "disabled") == 1,
            })
    }

    fn key(self) -> String {
        self.selection().key()
    }

    fn preview_key(self) -> String {
        self.selection().preview_key()
    }
}

/// `data-sm-density` of each step.
const DENSITIES: [&str; 4] = ["0", "-1", "-2", "-3"];

mod samples {
    use surface_docs_site::{demos::buttons::code, stories::buttons::STORY};
    use surface_material_html::{Node, Plain};

    use super::Controls;

    pub fn html(c: Controls) -> &'static str {
        code::HTML[c.selection().html_index(&STORY)]
    }

    pub fn html_node(c: Controls) -> Option<Node<Plain>> {
        Some(code::node(c.selection().html_index(&STORY)))
    }

    pub fn canvas(c: Controls) -> &'static str {
        code::CANVAS[c.selection().canvas_index(&STORY)]
    }
}

mod preview {
    use surface_docs_site::demos::buttons;
    pub use surface_docs_site::scene::Layout;

    use super::Controls;

    pub fn layout(c: Controls, width: f32) -> Layout {
        buttons::layout(&c.selection(), width)
    }
}

type PreviewApp = StoryApp<ButtonScene>;

fn app(controls: Controls, stacked: bool) -> PreviewApp {
    StoryApp::new(controls.selection(), stacked)
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn json() -> serde_json::Value {
    serde_json::from_str(JSON).unwrap()
}

fn family_ids() -> BTreeSet<String> {
    json()["families"]
        .as_array()
        .unwrap()
        .iter()
        .map(|family| family["id"].as_str().unwrap().to_owned())
        .collect()
}

fn site_from(text: &str) -> BTreeMap<String, String> {
    let coverage = Coverage::parse(text).unwrap();
    let build = Build {
        script: "pkg/site.js",
    };
    pages::render(&coverage, &build).unwrap()
}

fn site() -> BTreeMap<String, String> {
    site_from(JSON)
}

fn page<'a>(site: &'a BTreeMap<String, String>, path: &str) -> &'a str {
    site.get(path)
        .unwrap_or_else(|| panic!("the site has no {path}"))
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

/// Text of every `<pre>...<code>` block.
fn code_blocks(html: &str) -> Vec<String> {
    html.split("<pre")
        .skip(1)
        .map(|part| {
            let start = part.find("<code").expect("a <pre> holds <code>");
            let start = start + part[start..].find('>').unwrap() + 1;
            let end = part.find("</code>").unwrap();
            unescape(&part[start..end])
        })
        .collect()
}

#[test]
fn the_family_table_matches_the_coverage_file_and_the_token_groups() {
    let table: BTreeSet<String> = FAMILIES.iter().map(|f| f.id.to_owned()).collect();
    assert_eq!(table, family_ids());
    assert_eq!(table.len(), FAMILIES.len(), "a family is listed twice");
    for group in GROUPS {
        let path = root().join(format!(
            "crates/surface-material-tokens/src/components/{}.rs",
            group.id
        ));
        let text = std::fs::read_to_string(&path).unwrap();
        let header: String = text.lines().take_while(|l| l.starts_with("//!")).collect();
        let listed: BTreeSet<&str> = header.split('`').skip(1).step_by(2).collect();
        let ours: BTreeSet<&str> = FAMILIES
            .iter()
            .filter(|f| f.group == group.id)
            .map(|f| f.id)
            .collect();
        assert_eq!(ours, listed, "{}", group.id);
    }
}

#[test]
fn every_family_has_a_page_and_the_overview_links_it() {
    let site = site();
    let overview = page(&site, "components/index.html");
    let pages: BTreeSet<String> = site
        .keys()
        .filter_map(|path| path.strip_prefix("components/")?.strip_suffix(".html"))
        .filter(|name| *name != "index")
        .map(str::to_owned)
        .collect();
    assert_eq!(pages, family_ids());
    for family in FAMILIES {
        assert!(
            overview.contains(&format!("href=\"{}.html\"", family.id)),
            "{}",
            family.id
        );
        let page = page(&site, &format!("components/{}.html", family.id));
        // The board names the page of the `buttons` family "Button".
        let name = if family.id == "buttons" {
            "Button"
        } else {
            family.name
        };
        assert!(page.contains(&format!("<h1>{name}</h1>")), "{}", family.id);
        if !stories::ALL.iter().any(|story| story.family == family.id) {
            assert!(
                page.contains("The demo for this family is not built yet."),
                "{}",
                family.id
            );
        }
    }
}

#[test]
fn a_family_without_a_table_entry_is_an_error() {
    let mut data = json();
    let mut extra = data["families"][0].clone();
    extra["id"] = "new-family".into();
    data["families"].as_array_mut().unwrap().push(extra);
    let coverage = Coverage::parse(&data.to_string()).unwrap();
    let error = pages::render(&coverage, &Build { script: "x.js" }).unwrap_err();
    assert!(error.contains("new-family"), "{error}");
}

#[test]
fn statuses_come_only_from_the_coverage_file() {
    let count = |html: &str, status: &str| html.matches(&format!("st st-{status}\"")).count();
    let mut data = json();
    for family in data["families"].as_array_mut().unwrap() {
        for track in ["canvas_native", "canvas_web", "html"] {
            family["tracks"][track]["status"] = "declared".into();
        }
    }
    let changed = site_from(&data.to_string());
    let overview = page(&changed, "components/index.html");
    // 3 tracks of 40 families, and 1 entry in the legend.
    assert_eq!(count(overview, "declared"), 121);
    assert_eq!(count(overview, "complete"), 1);
    let button = page(&changed, "components/buttons.html");
    assert_eq!(count(button, "declared"), 3);
    assert_eq!(count(button, "complete") + count(button, "partial"), 0);
}

#[test]
fn the_overview_shows_the_legend_the_filters_and_what_has_not_run() {
    let site = site();
    let overview = page(&site, "components/index.html");
    let data = json();
    for (_, text) in data["statuses"].as_object().unwrap() {
        assert!(overview.contains(text.as_str().unwrap()));
    }
    for item in data["not_run"].as_array().unwrap() {
        assert!(overview.contains(item.as_str().unwrap()));
    }
    assert!(overview.contains(data["inspected"].as_str().unwrap()));
    assert!(overview.contains("type=\"search\""));
    assert!(overview.contains("data-filter=\"all\""));
    assert!(overview.contains("data-filter=\"partial\""));
    assert!(overview.contains("No family matches"));
}

/// `html` without the block of the HTML output view.
fn without_markup_block(html: &str) -> String {
    let Some(at) = html.find("<code id=\"code-markup\">") else {
        return html.to_owned();
    };
    let start = html[..at].rfind("<pre").unwrap();
    let end = at + html[at..].find("</pre>").unwrap() + "</pre>".len();
    format!("{}{}", &html[..start], &html[end..])
}

#[test]
fn each_page_with_an_html_demo_has_one_markup_block() {
    let demos: BTreeSet<String> = surface_docs_site::demos::DEMOS
        .iter()
        .filter(|demo| demo.node.is_some())
        .map(|demo| format!("components/{}.html", demo.story.family))
        .collect();
    let site = site();
    for (path, html) in site.iter().filter(|(p, _)| p.ends_with(".html")) {
        let wanted = usize::from(demos.contains(path));
        assert_eq!(html.matches("id=\"code-markup\"").count(), wanted, "{path}");
    }
    let button = page(&site, "components/buttons.html");
    let block =
        code_blocks(&button[button.find("<details class=\"htmlout\">").unwrap()..]).remove(0);
    let data: serde_json::Value =
        serde_json::from_str(page(&site, "assets/buttons-code.json")).unwrap();
    let key = format!("{}|0", Controls::default().preview_key());
    assert_eq!(data["html"][key], block);
}

#[test]
fn every_code_block_is_the_text_of_a_sample_file() {
    let toml = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/desktop.Cargo.toml"),
    )
    .unwrap();
    let mut allowed = vec![toml];
    for demo in &surface_docs_site::demos::DEMOS {
        let default = Selection::of(demo.story);
        for sample in [
            demo.html.get(default.html_index(demo.story)),
            demo.canvas.get(default.canvas_index(demo.story)),
        ]
        .into_iter()
        .flatten()
        {
            allowed.push((*sample).to_owned());
        }
    }
    let mut found = Vec::new();
    for (path, html) in site().iter().filter(|(p, _)| p.ends_with(".html")) {
        // The HTML output view is not a sample file; `markup.rs` checks it.
        let html = without_markup_block(html);
        for block in code_blocks(&html) {
            assert!(!block.trim().is_empty(), "{path}");
            assert!(allowed.contains(&block), "{path}: {block}");
            found.push(block);
        }
    }
    for sample in &allowed {
        assert!(found.contains(sample), "not on a page: {sample}");
    }
}

#[test]
fn the_code_of_every_combination_is_a_compiled_sample() {
    let site = site();
    let data: serde_json::Value =
        serde_json::from_str(page(&site, "assets/buttons-code.json")).unwrap();
    let mut entries = data.as_object().unwrap().clone();
    entries.remove("html");
    assert_eq!(entries.len(), 800);
    for controls in Controls::all() {
        let entry = &data[controls.key()];
        assert_eq!(entry["html"], samples::html(controls), "{}", controls.key());
        assert_eq!(entry["canvas"], samples::canvas(controls));
    }
}

#[test]
fn a_sample_says_what_its_controls_say() {
    let default = Controls::default();
    assert!(samples::html(default).contains("pub fn save_button() -> Node<Plain>"));
    assert!(!samples::html(default).contains(".appearance("));
    assert!(samples::canvas(default).contains("Theme::light()"));
    let other = Controls {
        variant: 3,
        size: 4,
        shape: 1,
        density: 2,
        dark: true,
        disabled: true,
    };
    let html = samples::html(other);
    for part in [
        "ButtonAppearance::Outlined",
        "ButtonSize::ExtraLarge",
        "ButtonShape::Square",
        "Density::Compact",
        ".disabled(true)",
    ] {
        assert!(html.contains(part), "{part}\n{html}");
    }
    let canvas = samples::canvas(other);
    for part in [
        "ButtonAppearance::Outlined",
        "ButtonSize::ExtraLarge",
        "ButtonShape::Square",
        "Theme::dark().with_density(Density::Compact)",
        "options.disabled = true;",
    ] {
        assert!(canvas.contains(part), "{part}\n{canvas}");
    }
    let node = render_node(&samples::html_node(other).unwrap());
    for part in [
        "sm-button--outlined",
        "sm-button--extra-large",
        "sm-button--square",
        "data-sm-density=\"-2\"",
        " disabled",
    ] {
        assert!(node.contains(part), "{part}\n{node}");
    }
}

/// The page holds one preview for each variant, size, shape and disabled
/// value. It sets density as the attribute that the builder writes.
#[test]
fn the_button_page_holds_100_previews_made_by_the_samples() {
    let site = site();
    let button = page(&site, "components/buttons.html");
    let mut previews = BTreeMap::new();
    for part in button.split("<template data-preview=\"").skip(1) {
        let (key, rest) = part.split_once("\">").unwrap();
        let (markup, _) = rest.split_once("</template>").unwrap();
        assert!(previews.insert(key.to_owned(), markup.to_owned()).is_none());
    }
    assert_eq!(previews.len(), 100);
    for controls in Controls::all() {
        let plain = &previews[&controls.preview_key()];
        let mut expected = render_node(&samples::html_node(controls).unwrap());
        if controls.density != 0 {
            let attr = format!(" data-sm-density=\"{}\"", DENSITIES[controls.density]);
            assert!(expected.contains(&attr), "{}", controls.key());
            expected = expected.replace(&attr, "");
        }
        assert_eq!(*plain, expected, "{}", controls.key());
    }
}

#[test]
fn the_button_page_works_without_javascript_and_without_webgpu() {
    let site = site();
    let button = page(&site, "components/buttons.html");
    assert!(button.contains("<noscript>"));
    assert!(button.contains("WebGPU is not available"));
    let default = render_node(&samples::html_node(Controls::default()).unwrap());
    let live = button.split("<template").next().unwrap();
    assert!(live.contains(&default), "no HTML version without a script");
    // Six groups of controls, off until the script takes over.
    for label in ["Variant", "Size", "Shape", "Density", "Theme", "Disabled"] {
        assert!(button.contains(label), "{label}");
    }
    assert!(!button.contains("Preview without WebGPU"));
}

struct Fonts;

impl TextMeasurer for Fonts {
    fn measure(&mut self, text: &str, font: f32, width: Option<f32>) -> (f32, f32) {
        let natural = text.chars().count() as f32 * font * 0.6;
        let limit = width.unwrap_or(natural).max(font);
        (natural.min(limit), font * 1.5)
    }
}

fn paint(controls: Controls) -> ExtendedDisplayList {
    let mut runtime = Runtime::new(app(controls, false)).unwrap();
    runtime.set_reduced_motion(true);
    runtime.render_extended(360., 220., &mut Fonts).unwrap()
}

#[test]
fn each_of_the_six_controls_changes_both_versions() {
    let base = Controls::default();
    let changed = [
        Controls { variant: 3, ..base },
        Controls { size: 3, ..base },
        Controls { shape: 1, ..base },
        Controls { density: 2, ..base },
        Controls { dark: true, ..base },
        Controls {
            disabled: true,
            ..base
        },
    ];
    let before = format!("{:?}", paint(base).ops());
    for controls in changed {
        assert_ne!(
            format!("{:?}", paint(controls).ops()),
            before,
            "canvas {}",
            controls.key()
        );
        let html = |c: Controls| {
            (
                render_node(&samples::html_node(c).expect("a sample")),
                c.dark,
            )
        };
        assert_ne!(html(controls), html(base), "html {}", controls.key());
    }
}

#[test]
fn the_home_page_shows_the_cargo_sample_with_the_current_repository() {
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/desktop.Cargo.toml"),
    )
    .unwrap();
    let manifest: toml::Table = toml::from_str(&text).unwrap();
    let dependencies = manifest["dependencies"].as_table().expect("dependencies");
    assert!(!dependencies.is_empty());
    for (name, dependency) in dependencies {
        assert!(
            root().join(format!("crates/{name}/Cargo.toml")).is_file(),
            "no crate {name}"
        );
        assert_eq!(
            dependency["git"].as_str(),
            Some("https://github.com/chrischeng-c4/surface")
        );
    }
    let site = site();
    assert!(code_blocks(page(&site, "index.html")).contains(&text));
}

#[test]
fn pages_link_the_current_repository_and_only_existing_files() {
    let site = site();
    // Home, overview and one page for each family.
    assert_eq!(site.keys().filter(|p| p.ends_with(".html")).count(), 42);
    for (path, html) in site.iter().filter(|(p, _)| p.ends_with(".html")) {
        assert!(!html.contains("faberline/surface"), "{path}");
        assert!(
            html.contains("https://github.com/chrischeng-c4/surface"),
            "{path}"
        );
        assert!(html.contains("<html lang=\"en\">"), "{path}");
        let base = Path::new(path).parent().unwrap();
        for part in html
            .split("<template")
            .next()
            .unwrap()
            .split("href=\"")
            .skip(1)
        {
            let target = part.split('"').next().unwrap();
            let target = target.split('#').next().unwrap();
            if target.is_empty() || target.starts_with("https://") || target.starts_with("data:") {
                continue;
            }
            let mut full: Vec<&str> = base.iter().map(|p| p.to_str().unwrap()).collect();
            for segment in target.split('/') {
                match segment {
                    ".." => {
                        full.pop().expect("inside the site");
                    }
                    other => full.push(other),
                }
            }
            assert!(site.contains_key(&full.join("/")), "{path}: {target}");
        }
    }
}

/// The components bring their own CSS. The site sheet only lays out pages,
/// and a broken rule would silently drop all rules after it.
#[test]
fn the_site_stylesheet_is_balanced_and_holds_no_component_rules() {
    let site = site();
    let css = page(&site, "assets/site.css");
    for line in css.lines() {
        assert_eq!(
            line.matches('{').count(),
            line.matches('}').count(),
            "{line}"
        );
    }
    assert!(!css.contains("@layer"));
}

#[test]
fn the_overview_lists_each_group_in_the_order_of_the_board() {
    let site = site();
    let overview = page(&site, "components/index.html");
    let at = |id: &str| overview.find(&format!("href=\"{id}.html\"")).unwrap();
    for pair in FAMILIES.windows(2) {
        assert!(
            at(pair[0].id) < at(pair[1].id),
            "{} {}",
            pair[0].id,
            pair[1].id
        );
    }
}

/// A reader copies these blocks, so they are formatted as `cargo fmt` would.
#[test]
fn every_sample_is_formatted() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("samples");
    std::fs::create_dir_all(&dir).unwrap();
    let mut files = Vec::new();
    use surface_docs_site::demos::DEMOS;
    for demo in &DEMOS {
        for (kind, texts) in [("html", demo.html), ("canvas", demo.canvas)] {
            for (index, text) in texts.iter().enumerate() {
                let path = dir.join(format!("{}_{kind}_{index}.rs", demo.story.family));
                std::fs::write(&path, text).unwrap();
                files.push(path);
            }
        }
    }
    let output = std::process::Command::new("rustfmt")
        .args(["--check", "--edition", "2021", "--color", "never"])
        .args(&files)
        .output()
        .expect("rustfmt is installed");
    let diff = String::from_utf8_lossy(&output.stdout);
    let first: String = diff.lines().take(30).collect::<Vec<_>>().join("\n");
    assert!(output.status.success(), "{first}");
}

/// The live part of the Button page between two headings, without templates.
fn section<'a>(html: &'a str, id: &str) -> &'a str {
    let start = html
        .find(&format!("aria-labelledby=\"{id}\""))
        .unwrap_or_else(|| panic!("no section {id}"));
    let part = &html[start..];
    &part[..part.find("</section>").expect("a closed section")]
}

/// The States section holds pictures of five states, in HTML only.
#[test]
fn the_states_section_shows_five_html_cards_out_of_the_tab_order() {
    let site = site();
    let button = page(&site, "components/buttons.html");
    let states = section(button, "states");
    let cards: Vec<&str> = states.split("class=\"stc\"").skip(1).collect();
    let expected = [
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
    assert_eq!(cards.len(), expected.len());
    for (card, (state, name, class, note)) in cards.iter().zip(expected) {
        assert!(card.contains(&format!("data-state=\"{state}\"")), "{card}");
        assert!(card.contains(&format!(">{name}</span>")), "{card}");
        assert!(card.contains(note), "{card}");
        assert_eq!(card.matches("<button").count(), 1, "{card}");
        assert!(card.contains("tabindex=\"-1\""), "{card}");
        assert!(card.contains("sm-button--filled"), "{card}");
        assert!(card.contains(class), "{card}");
        let tag = &card[card.find("<button").unwrap()..];
        let tag = &tag[..tag.find('>').unwrap()];
        assert_eq!(tag.contains(" disabled"), state == "disabled", "{tag}");
    }
    assert!(!states.contains("<canvas"));
    assert!(states.contains(
        "The HTML version, with the variant, size, shape, density and theme chosen above. \
         To see these states on WebGPU, use the button in the WebGPU preview."
    ));
    assert!(button.find("id=\"try\"") < button.find("id=\"states\""));
    assert!(button.find("id=\"states\"") < button.find("id=\"code\""));
}

#[test]
fn the_button_page_has_one_canvas_and_unique_ids() {
    let site = site();
    let button = page(&site, "components/buttons.html");
    assert_eq!(button.matches("<canvas").count(), 1);
    assert!(button
        .contains("Hover the top button, move to it with Tab, or press it to see its states."));
    let live = button.split("<template").next().unwrap();
    let mut ids = BTreeSet::new();
    for part in live.split(" id=\"").skip(1) {
        let id = part.split('"').next().unwrap();
        assert!(ids.insert(id), "two elements have the id {id}");
    }
}

const FIXED: [&str; 2] = ["state-enabled", "state-disabled"];

fn run(controls: Controls, width: f32) -> (Runtime<PreviewApp>, preview::Layout) {
    let layout = preview::layout(controls, width);
    let mut runtime = Runtime::new(app(controls, layout.stacked)).unwrap();
    runtime.set_reduced_motion(true);
    runtime
        .render_extended(width, layout.height, &mut Fonts)
        .unwrap();
    (runtime, layout)
}

/// Style, size and disabled state of a canvas node and all its descendants.
fn look(runtime: &Runtime<PreviewApp>, id: &str) -> String {
    let dom = runtime.dom();
    let root = dom.by_id(id).unwrap_or_else(|| panic!("no node {id}"));
    let mut nodes = vec![root];
    let mut out = String::new();
    while let Some(id) = nodes.pop() {
        let bounds = runtime.computed().unwrap().nodes[id.index()].bounds;
        let node = dom.get(id).unwrap();
        out += &format!(
            "{:?} {} {} {};",
            node.style(),
            node.is_disabled(),
            bounds.width,
            bounds.height
        );
        nodes.extend(dom.children(id));
    }
    out
}

#[test]
fn the_fixed_canvas_buttons_follow_every_control_but_disabled() {
    let base = Controls::default();
    let (runtime, _) = run(base, 460.);
    let before = FIXED.map(|id| look(&runtime, id));
    assert_ne!(before[0], before[1]);
    for controls in [
        Controls { variant: 3, ..base },
        Controls { size: 3, ..base },
        Controls { shape: 1, ..base },
        Controls { density: 2, ..base },
        Controls { dark: true, ..base },
    ] {
        let (runtime, _) = run(controls, 460.);
        assert_ne!(look(&runtime, FIXED[0]), before[0], "{}", controls.key());
        // A disabled button of another variant can look the same.
        if controls.variant == base.variant {
            assert_ne!(look(&runtime, FIXED[1]), before[1], "{}", controls.key());
        }
    }
    let (runtime, _) = run(
        Controls {
            disabled: true,
            ..base
        },
        460.,
    );
    assert_eq!(FIXED.map(|id| look(&runtime, id)), before);
}

/// Hover, focus and pressed come only from input on the live button.
#[test]
fn only_the_live_canvas_button_takes_input() {
    let (mut runtime, layout) = run(Controls::default(), 460.);
    for _ in 0..4 {
        runtime
            .dispatch(Event::FocusNext { reverse: false })
            .unwrap();
        assert_eq!(runtime.focused(), Some("save"));
    }
    let center = |runtime: &Runtime<PreviewApp>, id: &str| {
        let node = runtime.dom().by_id(id).unwrap();
        let b = runtime.computed().unwrap().nodes[node.index()].bounds;
        (b.x + b.width / 2., b.y + b.height / 2.)
    };
    let (mut runtime, _) = run(Controls::default(), 460.);
    for id in FIXED {
        let (x, y) = center(&runtime, id);
        let before = format!(
            "{:?}",
            runtime
                .render_extended(460., layout.height, &mut Fonts)
                .unwrap()
                .ops()
        );
        runtime.dispatch(Event::PointerMove { x, y }).unwrap();
        runtime.dispatch(Event::PointerDown { x, y }).unwrap();
        let after = format!(
            "{:?}",
            runtime
                .render_extended(460., layout.height, &mut Fonts)
                .unwrap()
                .ops()
        );
        assert_eq!(after, before, "{id}");
        runtime.dispatch(Event::PointerUp { x, y }).unwrap();
        assert_eq!(runtime.focused(), None, "{id}");
    }
}

#[test]
fn the_canvas_buttons_fit_their_canvas() {
    for controls in Controls::all().filter(|c| !c.dark && !c.disabled) {
        for width in [300., 460., 640.] {
            let (runtime, layout) = run(controls, width);
            for id in ["save", FIXED[0], FIXED[1]] {
                let node = runtime.dom().by_id(id).unwrap_or_else(|| panic!("no {id}"));
                let b = runtime.computed().unwrap().nodes[node.index()].bounds;
                assert!(
                    b.x >= 0.
                        && b.y >= 0.
                        && b.x + b.width <= width
                        && b.y + b.height <= layout.height,
                    "{} {id} at {width}: {b:?} in {}",
                    controls.key(),
                    layout.height
                );
            }
        }
    }
    let large = Controls {
        size: 4,
        ..Controls::default()
    };
    assert!(preview::layout(large, 300.).stacked);
    assert!(!preview::layout(Controls::default(), 460.).stacked);
}

/// Each track has its own status here, so a status under another track's
/// label cannot pass.
#[test]
fn each_status_stands_beside_the_label_of_its_own_track() {
    let tracks = [
        ("canvas_native", "Canvas, native", "declared"),
        ("canvas_web", "Canvas, web", "partial"),
        ("html", "HTML", "none"),
    ];
    let mut data = json();
    for family in data["families"].as_array_mut().unwrap() {
        for (key, _, status) in tracks {
            family["tracks"][key]["status"] = status.into();
        }
    }
    let changed = site_from(&data.to_string());
    let overview = page(&changed, "components/index.html");
    // The column headings name the tracks in the order of the cells.
    assert!(overview.contains(
        "<span>Family</span><span>Canvas, native</span><span>Canvas, web</span><span>HTML</span>"
    ));
    for family in FAMILIES {
        let path = format!("components/{}.html", family.id);
        let own = page(&changed, &path);
        let link = format!("href=\"{}.html\"", family.id);
        let row = &overview[overview.find(&link).expect("a row")..];
        let row = &row[..row.find("</li>").unwrap()];
        let chip = |status: &str| {
            format!("<span class=\"st st-{status}\"><span class=\"mk\"></span>{status}</span>")
        };
        let in_order = |html: &str, class: &str| {
            let at: Vec<usize> = tracks
                .iter()
                .map(|(_, label, status)| {
                    let cell = format!("<span class=\"{class}\">{label}</span>{}", chip(status));
                    html.find(&cell)
                        .unwrap_or_else(|| panic!("{}: no {cell}", family.id))
                })
                .collect();
            assert!(at.windows(2).all(|p| p[0] < p[1]), "{}: {at:?}", family.id);
        };
        in_order(row, "trk-l");
        in_order(own, "tkl");
    }
}

/// Values of `name="..."` in the text, such as `href` or `src`.
fn attribute_values(text: &str, name: &str) -> Vec<String> {
    let mut values = Vec::new();
    let mut rest = text;
    let key = format!("{name}=\"");
    while let Some(at) = rest.find(&key) {
        let after = &rest[at + key.len()..];
        let end = after.find('"').expect("a closing quote");
        values.push(after[..end].to_owned());
        rest = &after[end..];
    }
    values
}

/// Values of `call("...")` or `from "..."` in a script.
fn script_values(text: &str, call: &str) -> Vec<String> {
    let mut values = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(call) {
        let after = &rest[at + call.len()..];
        let end = after.find('"').expect("a closing quote");
        values.push(after[..end].to_owned());
        rest = &after[end..];
    }
    values
}

/// Where `reference` leads from the file at `from`, relative to the site
/// root. `None` when it leaves the root, which would break below a sub-path.
fn resolve(from: &str, reference: &str) -> Option<String> {
    let reference = reference.split(['#', '?']).next().unwrap();
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    if reference.starts_with('/') {
        return None;
    }
    for part in reference.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    Some(parts.join("/"))
}

/// Every page and script of the site must refer only to files that the site
/// has, relative to the place where it is loaded. The site is served below
/// `/surface/`, so a path that starts with `/` or leaves the site root would
/// break there. The wasm module lives below `pkg/`, which the build adds.
#[test]
fn links_are_relative_and_resolve_below_a_sub_path() {
    let site = site();
    let mut checked = 0;
    let mut check = |loaded_from: &str, reference: &str| {
        checked += 1;
        if reference.is_empty()
            || reference.starts_with('#')
            || reference.starts_with("data:")
            || reference.starts_with("https://")
        {
            return;
        }
        let target = resolve(loaded_from, reference).unwrap_or_else(|| {
            panic!("{loaded_from}: `{reference}` is absolute or leaves the site")
        });
        assert!(
            site.contains_key(&target) || target.starts_with("pkg/"),
            "{loaded_from}: `{reference}` is not a file of the site"
        );
    };
    for (path, text) in &site {
        if path.ends_with(".html") {
            for name in ["href", "src", "data-wasm", "data-code"] {
                for reference in attribute_values(text, name) {
                    check(path, &reference);
                }
            }
        }
    }
    // The page script is loaded by the home page and the component pages.
    // Its `import` is relative to the script. It fetches the URL that the
    // component page gives in `data-code`, which is checked above.
    let script = &site["assets/site.js"];
    for reference in script_values(script, "from \"") {
        check("assets/site.js", &reference);
    }
    assert!(checked > 200, "only {checked} references were checked");
}
