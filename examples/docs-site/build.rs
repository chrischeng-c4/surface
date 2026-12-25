//! Makes the code of each story from its base files: one `.rs` file for each
//! combination of controls, density and, on the canvas, theme. It also reads
//! the option types, the builders and the docs. A wrong story fails the build.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

#[path = "build/mod.rs"]
mod checks;
mod story {
    pub use surface_docs_stories::story::*;
}

#[allow(dead_code)]
#[path = "src/families.rs"]
mod families;

use surface_docs_stories::stories;

use checks::{check, code, code::copy, docs, source, table};
use story::{Form, Line, Story};

/// Values of the two controls that the template adds: density and theme.
const DENSITY_VALUES: usize = 4;
const THEME_VALUES: usize = 2;
const DENSITIES: [&str; DENSITY_VALUES] = ["Standard", "Comfortable", "Compact", "Dense"];
const HTML_CRATE: &str = "surface_material_html";
const CANVAS_CRATE: &str = "surface_material";

/// Mixed radix digits, the last one fastest.
fn digits(mut n: usize, radix: &[usize]) -> Vec<usize> {
    let mut out = vec![0; radix.len()];
    for (digit, base) in out.iter_mut().zip(radix).rev() {
        *digit = n % base;
        n /= base;
    }
    out
}

/// One compiled module for each different text, and the module of each
/// combination.
#[derive(Default)]
struct Samples {
    texts: Vec<String>,
    of: Vec<usize>,
    seen: HashMap<String, usize>,
}

impl Samples {
    fn add(&mut self, text: String) {
        let next = self.texts.len();
        let n = *self.seen.entry(text.clone()).or_insert(next);
        if n == next {
            self.texts.push(text);
        }
        self.of.push(n);
    }

    /// Writes the files, their modules and the table of their texts.
    fn write(&self, out: &Path, name: &str, kind: &str, gate: &str, all: &mut String) {
        for (n, text) in self.texts.iter().enumerate() {
            let file = format!("{name}_{kind}_{n}.rs");
            fs::write(out.join(&file), text).unwrap();
            writeln!(
                all,
                "{gate}mod {kind}_{n} {{\n    include!(concat!(env!(\"OUT_DIR\"), \"/{file}\"));\n}}"
            )
            .unwrap();
        }
        let upper = kind.to_uppercase();
        writeln!(all, "pub static {upper}: [&str; {}] = [", self.of.len()).unwrap();
        for n in &self.of {
            writeln!(
                all,
                "    include_str!(concat!(env!(\"OUT_DIR\"), \"/{name}_{kind}_{n}.rs\")),"
            )
            .unwrap();
        }
        all.push_str("];\n");
    }
}

/// Whether `text` calls `name`.
fn calls(text: &str, name: &str) -> bool {
    text.match_indices(name).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = &text[at + name.len()..];
        !before.is_some_and(|c| c.is_alphanumeric() || c == '_')
            && (after.starts_with('(') || after.starts_with("::<"))
    })
}

/// All `.rs` files of a folder, by path from the repository root.
fn sources(root: &Path, dir: &str) -> Vec<(String, String)> {
    let mut files = Vec::new();
    let mut entries: Vec<_> = fs::read_dir(root.join(dir))
        .unwrap_or_else(|error| panic!("{dir}: {error}"))
        .map(|entry| entry.unwrap())
        .collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = format!("{dir}/{}", entry.file_name().to_string_lossy());
        if entry.path().is_dir() {
            files.extend(self::sources(root, &path));
        } else if path.ends_with(".rs") {
            files.push((path, fs::read_to_string(entry.path()).unwrap()));
        }
    }
    files
}

struct Crate {
    form: Form,
    sources: Vec<(String, String)>,
}

fn story_code(
    root: &Path,
    out: &Path,
    folder: &str,
    story: &Story,
    crates: &[Crate; 2],
) -> Result<(), String> {
    let dir = root.join("examples/docs-site/stories").join(folder);
    let read = |file: &str| fs::read_to_string(dir.join(file)).ok();
    let (html, canvas) = (read("html.rs"), read("canvas.rs"));
    check::story(story, folder, html.is_some(), canvas.is_some())?;
    check::limits(story)?;
    check::listed(story, &families::FAMILIES.map(|family| family.id))?;
    let preview = check::preview(folder, read("preview.rs"))?;
    check::reads(story, &preview)?;

    let types = &story.types;
    let fields = |names: &[&str], krate: &Crate| source::options(folder, names, &krate.sources);
    let [canvas_crate, html_crate] = crates;
    let canvas_fields = fields(types.canvas, canvas_crate)?;
    let html_fields = fields(types.html, html_crate)?;
    check::lines(story, &canvas_fields, &html_fields)?;
    for (form, base) in [(Form::Canvas, &canvas), (Form::Html, &html)] {
        if let Some(base) = base {
            check::changes(story, form, base)?;
        }
    }

    // Docs.
    let sections = match story.doc {
        Some((path, within)) => {
            let text = fs::read_to_string(root.join(path))
                .map_err(|error| format!("story `{folder}`: {path}: {error}"))?;
            Some((path, docs::sections(folder, path, within, &text)?))
        }
        None => None,
    };
    let notes = sections.as_ref().map_or(&[][..], |(_, s)| &s.notes[..]);
    let rows = table::build(folder, &canvas_fields, &html_fields, notes)?;
    check::table_complete(folder, &rows, types.canvas, &canvas_crate.sources)?;
    check::table_complete(folder, &rows, types.html, &html_crate.sources)?;

    // Builders: the one that each base file calls, then the others.
    let mut shown = String::new();
    let mut others = String::new();
    let mut styles = Vec::new();
    for (krate, base, own) in [
        (canvas_crate, &canvas, types.canvas),
        (html_crate, &html, types.html),
    ] {
        let Some(base) = base else { continue };
        let all: Vec<&str> = [own, types.other].concat();
        let found = source::builders(&all, &krate.sources);
        let mut any = false;
        // A control value can put another builder call in place of the last
        // expression. The page code then calls that builder too.
        let replaced: Vec<&str> = story
            .controls
            .iter()
            .flat_map(|control| control.values)
            .filter_map(|value| match krate.form {
                Form::Html => value.html.as_ref(),
                Form::Canvas => value.canvas.as_ref(),
            })
            .filter_map(|line| line.code.strip_prefix(check::CALL))
            .collect();
        for builder in found {
            let form = format!("Form::{:?}", krate.form);
            if calls(base, &builder.name) {
                any = true;
                if krate.form == Form::Html {
                    let css = code::style(&builder.file);
                    if root.join(&css).is_file() && !styles.contains(&css) {
                        styles.push(css);
                    }
                }
                writeln!(
                    shown,
                    "Shown {{ form: {form}, name: {:?}, returns: {:?}, file: {:?} }},",
                    builder.name, builder.returns, builder.file
                )
                .unwrap();
            } else if replaced.iter().any(|call| calls(call, &builder.name)) {
                writeln!(
                    shown,
                    "Shown {{ form: {form}, name: {:?}, returns: {:?}, file: {:?} }},",
                    builder.name, builder.returns, builder.file
                )
                .unwrap();
            } else {
                let doc = table::summary(&builder.doc);
                writeln!(
                    others,
                    "Builder {{ name: {:?}, form: {form}, doc: {doc:?}, file: {:?} }},",
                    builder.name, builder.file
                )
                .unwrap();
            }
        }
        if !any {
            return Err(format!(
                "story `{folder}`: its {} base file calls no builder of its types",
                krate.form.name()
            ));
        }
    }

    // Code of each combination.
    let counts: Vec<usize> = story.controls.iter().map(|c| c.values.len()).collect();
    let mut radix = counts.clone();
    radix.push(DENSITY_VALUES);
    let has_density = html_fields.iter().any(|field| field.name == "density");
    let mut html_samples = Samples::default();
    if let Some(base) = &html {
        check::marker(folder, "html.rs", base)?;
        for n in 0..radix.iter().product() {
            let at = digits(n, &radix);
            let density = at[counts.len()];
            let mut lines: Vec<&Line> = story
                .controls
                .iter()
                .zip(&at)
                .filter_map(|(control, value)| control.values[*value].html.as_ref())
                .collect();
            let added;
            if density != 0 && has_density {
                added = Line {
                    code: Box::leak(
                        format!(
                            "let options = options.density(Density::{});",
                            DENSITIES[density]
                        )
                        .into_boxed_str(),
                    ),
                    uses: &["Density"],
                };
                lines.push(&added);
            }
            html_samples.add(copy(base, HTML_CRATE, &lines, &[]));
        }
    }
    // The open form of an overlay, which a page shows without a script.
    let has_open = html_fields.iter().any(|field| field.name == "open");
    let mut open_samples = Samples::default();
    if let Some(base) = html.as_ref().filter(|_| has_open) {
        for n in 0..radix.iter().product() {
            let at = digits(n, &radix);
            let open = Line {
                code: "let options = options.open(true);",
                uses: &[],
            };
            let lines: Vec<&Line> = story
                .controls
                .iter()
                .zip(&at)
                .filter_map(|(control, value)| control.values[*value].html.as_ref())
                .chain([&open])
                .collect();
            open_samples.add(copy(base, HTML_CRATE, &lines, &[]));
        }
    }
    radix.push(THEME_VALUES);
    let mut canvas_samples = Samples::default();
    if let Some(base) = &canvas {
        check::marker(folder, "canvas.rs", base)?;
        if base.matches("Theme::light()").count() != 1 {
            return Err(format!(
                "story `{folder}`: canvas.rs needs one `Theme::light()`"
            ));
        }
        for n in 0..radix.iter().product() {
            let at = digits(n, &radix);
            let (density, dark) = (at[counts.len()], at[counts.len() + 1] == 1);
            let lines: Vec<&Line> = story
                .controls
                .iter()
                .zip(&at)
                .filter_map(|(control, value)| control.values[*value].canvas.as_ref())
                .collect();
            let mut theme = format!("Theme::{}()", if dark { "dark" } else { "light" });
            let mut uses = Vec::new();
            if density != 0 {
                write!(theme, ".with_density(Density::{})", DENSITIES[density]).unwrap();
                uses.push("Density");
            }
            let themed = base.replace("Theme::light()", &theme);
            canvas_samples.add(copy(&themed, CANVAS_CRATE, &lines, &uses));
        }
    }

    let mut all = String::new();
    // Without a `cfg`, so that a `preview.rs` names them without one.
    html_samples.write(out, folder, "html", "", &mut all);
    if !open_samples.of.is_empty() {
        open_samples.write(out, folder, "open", "", &mut all);
    }
    if let Some(base) = &html {
        let name = check::sample(folder, "html.rs", base)?
            .sig
            .ident
            .to_string();
        for (function, kind, samples) in [
            ("node", "html", &html_samples),
            ("open_node", "open", &open_samples),
        ] {
            if samples.of.is_empty() {
                continue;
            }
            writeln!(
                all,
                "#[allow(dead_code)]\npub fn {function}(index: usize) -> surface_material_html::Node<surface_material_html::Plain> {{\n    const ALL: [fn() -> surface_material_html::Node<surface_material_html::Plain>; {}] = [",
                samples.of.len()
            )
            .unwrap();
            for n in &samples.of {
                writeln!(all, "        {kind}_{n}::{name},").unwrap();
            }
            all.push_str("    ];\n    ALL[index]()\n}\n");
        }
    }
    canvas_samples.write(out, folder, "canvas", "", &mut all);
    if let Some(base) = &canvas {
        // `canvas(index, ..)` with the parameters of the base function.
        let item = check::sample(folder, "canvas.rs", base)?;
        let name = item.sig.ident.to_string();
        let params: Vec<String> = item
            .sig
            .inputs
            .iter()
            .filter_map(|input| match input {
                syn::FnArg::Typed(arg) => match &*arg.pat {
                    syn::Pat::Ident(pat) => Some(pat.ident.to_string()),
                    _ => None,
                },
                syn::FnArg::Receiver(_) => None,
            })
            .collect();
        let start = base.find(&format!("pub fn {name}")).expect("the function");
        let end = start + base[start..].find('{').expect("a body");
        let signature = base[start..end]
            .replacen(&format!("fn {name}"), "fn canvas", 1)
            .replacen('(', "(index: usize, ", 1);
        let uses: String = base
            .split_inclusive(';')
            .take_while(|part| part.trim_start().starts_with("use "))
            .collect();
        writeln!(
            all,
            "#[allow(unused_imports)]\nmod dispatch {{\n{uses}\nuse super::*;\n{signature}{{\n    match index {{"
        )
        .unwrap();
        for (index, n) in canvas_samples.of.iter().enumerate() {
            writeln!(
                all,
                "        {index} => canvas_{n}::{name}({}),",
                params.join(", ")
            )
            .unwrap();
        }
        all.push_str(
            "        _ => unreachable!(\"no sample {index}\"),\n    }\n}\n}\npub use dispatch::canvas;\n",
        );
    }

    // What the page template shows.
    writeln!(
        all,
        "#[cfg(not(target_arch = \"wasm32\"))]\npub static META: crate::meta::Meta = {{\n    #[allow(unused_imports)]\n    use crate::{{meta::*, story::Form}};\n    Meta {{\n        rows: &["
    )
    .unwrap();
    for row in &rows {
        writeln!(
            all,
            "Row {{ name: {:?}, canvas: {:?}, html: {:?}, doc: {:?} }},",
            row.name, row.canvas, row.html, row.doc
        )
        .unwrap();
    }
    writeln!(all, "        ],\n        builders: &[\n{others}        ],\n        shown: &[\n{shown}        ],").unwrap();
    match &sections {
        Some((path, s)) => writeln!(
            all,
            "        doc: Some(Doc {{ path: {path:?}, usage: {:?}, accessibility: {:?} }}),",
            s.usage, s.accessibility
        )
        .unwrap(),
        None => all.push_str("        doc: None,\n"),
    }
    writeln!(all, "        styles: &{styles:?},").unwrap();
    all.push_str("    }\n};\n");
    fs::write(out.join(format!("{folder}.rs")), all).unwrap();
    Ok(())
}

/// The type of `preview.rs` that implements `Scene`.
fn scene(folder: &str, text: &str) -> String {
    syn::parse_file(text)
        .unwrap_or_else(|error| panic!("story `{folder}`: preview.rs: {error}"))
        .items
        .into_iter()
        .find_map(|item| {
            let syn::Item::Impl(block) = item else {
                return None;
            };
            let (_, path, _) = block.trait_?;
            if path.segments.last()?.ident != "Scene" {
                return None;
            }
            let syn::Type::Path(path) = *block.self_ty else {
                return None;
            };
            Some(path.path.segments.last()?.ident.to_string())
        })
        .unwrap_or_else(|| panic!("story `{folder}`: preview.rs has no `Scene`"))
}

/// The modules of the story folders, the list of demos, and the two calls that
/// pick one by family.
fn demos(manifest: &Path, out: &Path) {
    const NATIVE: &str = "#[cfg(not(target_arch = \"wasm32\"))]";
    let mut modules = String::new();
    let mut list = String::new();
    let mut layouts = String::new();
    let mut mounts = String::new();
    let mut visits = String::new();
    for (folder, _) in stories::FOLDERS {
        let module = folder.replace('-', "_");
        let dir = manifest.join("stories").join(folder);
        let preview = dir.join("preview.rs");
        writeln!(modules, "#[path = {preview:?}]\npub mod {module};").unwrap();
        // The base files, compiled as written. The pages show the copies.
        for (file, gate) in [("canvas", ""), ("html", NATIVE)] {
            let path = dir.join(format!("{file}.rs"));
            if path.is_file() {
                writeln!(
                    modules,
                    "{gate}\n#[allow(dead_code)]\n#[path = {path:?}]\nmod {module}_{file};"
                )
                .unwrap();
            }
        }
        let node = if dir.join("html.rs").is_file() {
            format!("Some({module}::code::node)")
        } else {
            "None".to_owned()
        };
        writeln!(
            list,
            "    crate::template::Demo {{ story: &crate::stories::{module}::STORY, meta: &{module}::code::META, text: &{module}::TEXT, html: &{module}::code::HTML, canvas: &{module}::code::CANVAS, node: {node} }},"
        )
        .unwrap();
        writeln!(
            layouts,
            "        {folder:?} => Some({module}::layout(selection, width)),"
        )
        .unwrap();
        let text = fs::read_to_string(&preview).unwrap();
        let scene = scene(folder, &text);
        writeln!(
            visits,
            "        $visit::<$crate::demos::{module}::{scene}>();"
        )
        .unwrap();
        writeln!(
            mounts,
            "        {folder:?} => crate::web::start(canvas, crate::scene::Page::new(crate::scene::StoryApp::<{module}::{scene}>::default()), on_start),"
        )
        .unwrap();
    }
    let count = stories::FOLDERS.len();
    let all = format!(
        "{modules}
{NATIVE}
pub static DEMOS: [crate::template::Demo; {count}] = [
{list}];

/// Calls `$visit::<Scene>()` for the scene of each story. For the tests.
{NATIVE}
#[macro_export]
macro_rules! each_scene {{
    ($visit:ident) => {{{{
{visits}    }}}};
}}

/// The canvas height of one family at one width.
pub fn layout(family: &str, selection: &Selection, width: f32) -> Option<Layout> {{
    match family {{
{layouts}        _ => None,
    }}
}}

#[cfg(target_arch = \"wasm32\")]
pub fn mount(
    family: &str,
    canvas: web_sys::HtmlCanvasElement,
    on_start: js_sys::Function,
) -> Result<(), wasm_bindgen::JsValue> {{
    match family {{
{mounts}        _ => Err(wasm_bindgen::JsValue::from_str(\"no demo\")),
    }}
}}
"
    );
    fs::write(out.join("demos.rs"), all).unwrap();
}

fn main() {
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("set by cargo"));
    let root = manifest.join("../..");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("set by cargo"));
    let crates = [
        (Form::Canvas, "crates/surface-material/src"),
        (Form::Html, "crates/surface-material-html/src"),
    ]
    .map(|(form, dir)| {
        println!("cargo:rerun-if-changed={}", root.join(dir).display());
        Crate {
            form,
            sources: sources(&root, dir),
        }
    });
    for path in [
        "build.rs",
        "build",
        "stories",
        "src/story.rs",
        "src",
        "assets/site.js",
        "assets/site.css",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    println!(
        "cargo:rerun-if-changed={}",
        root.join("docs/material-web").display()
    );
    for file in checks::PAGE_CODE {
        let text = fs::read_to_string(manifest.join(file)).unwrap();
        check::page_code(file, &text, &stories::ALL).unwrap_or_else(|error| panic!("{error}"));
    }
    for (folder, story) in stories::FOLDERS {
        story_code(&root, &out, folder, story, &crates).unwrap_or_else(|error| panic!("{error}"));
    }
    demos(&manifest, &out);
}
