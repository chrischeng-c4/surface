//! Writes one `.rs` file for each sample: a variant, size, shape, density,
//! theme (canvas only) and disabled value. The site compiles these files,
//! calls them for the previews and shows their text.

use std::{env, fmt::Write as _, fs, path::PathBuf};

const VARIANTS: [&str; 5] = ["Elevated", "Filled", "Tonal", "Outlined", "Text"];
const SIZES: [&str; 5] = ["ExtraSmall", "Small", "Medium", "Large", "ExtraLarge"];
const SHAPES: [&str; 2] = ["Round", "Square"];
const DENSITIES: [&str; 4] = ["Standard", "Comfortable", "Compact", "Dense"];

/// `use path::{..};` as rustfmt writes it.
fn import(path: &str, names: &[&str]) -> String {
    let line = format!("use {path}::{{{}}};", names.join(", "));
    if line.len() <= 100 {
        return line + "\n";
    }
    let mut out = format!("use {path}::{{\n");
    let mut row = String::new();
    for name in names {
        if !row.is_empty() && row.len() + name.len() + 2 > 96 {
            writeln!(out, "    {row}").unwrap();
            row.clear();
        }
        if !row.is_empty() {
            row.push(' ');
        }
        row.push_str(name);
        row.push(',');
    }
    writeln!(out, "    {row}\n}};").unwrap();
    out
}

fn html(v: usize, s: usize, shape: usize, density: usize, disabled: bool) -> String {
    let mut names = vec!["button", "ButtonAction", "ButtonOptions"];
    let mut chain = String::new();
    let mut set = |name: &'static str, call: String| {
        names.push(name);
        writeln!(chain, "            .{call}").unwrap();
    };
    if v != 1 {
        let call = format!("appearance(ButtonAppearance::{})", VARIANTS[v]);
        set("ButtonAppearance", call);
    }
    if s != 1 {
        set("ButtonSize", format!("size(ButtonSize::{})", SIZES[s]));
    }
    if shape != 0 {
        set(
            "ButtonShape",
            format!("shape(ButtonShape::{})", SHAPES[shape]),
        );
    }
    if density != 0 {
        set(
            "Density",
            format!("density(Density::{})", DENSITIES[density]),
        );
    }
    if disabled {
        writeln!(chain, "            .disabled(true)").unwrap();
    }
    names.extend(["Node", "Plain", "SubmitAction"]);
    // rustfmt order: functions first, then types by name.
    names[1..].sort_unstable();
    // The layout that rustfmt gives the call, with and without a chain.
    let call = if chain.is_empty() {
        "button::<Plain>(ButtonOptions::new(\n        \"save\",\n        \"Save\",\n        ButtonAction::Submit(SubmitAction::new()),\n    ))".to_owned()
    } else {
        format!(
            "button::<Plain>(\n        ButtonOptions::new(\"save\", \"Save\", ButtonAction::Submit(SubmitAction::new()))\n{},\n    )",
            chain.trim_end()
        )
    };
    format!(
        "{}\npub fn save_button() -> Node<Plain> {{\n    {call}\n    .expect(\"valid button\")\n}}\n",
        import("surface_material_html", &names),
    )
}

fn canvas(v: usize, s: usize, shape: usize, density: usize, dark: bool, disabled: bool) -> String {
    let mut names = vec!["ButtonOptions", "Theme"];
    let mut set = String::new();
    if v != 1 {
        names.push("ButtonAppearance");
        writeln!(
            set,
            "    options.appearance = ButtonAppearance::{};",
            VARIANTS[v]
        )
        .unwrap();
    }
    if s != 1 {
        names.push("ButtonSize");
        writeln!(set, "    options.size = ButtonSize::{};", SIZES[s]).unwrap();
    }
    if shape != 0 {
        names.push("ButtonShape");
        writeln!(set, "    options.shape = ButtonShape::{};", SHAPES[shape]).unwrap();
    }
    if disabled {
        set.push_str("    options.disabled = true;\n");
    }
    let mut theme = format!("Theme::{}()", if dark { "dark" } else { "light" });
    if density != 0 {
        names.push("Density");
        write!(theme, ".with_density(Density::{})", DENSITIES[density]).unwrap();
    }
    names.sort_unstable();
    let binding = if set.is_empty() {
        "options"
    } else {
        "mut options"
    };
    format!(
        "use surface_app::View;\n{}\npub fn save_button<M>(on_press: M) -> View<M> {{\n    let theme = {theme};\n    let {binding} = ButtonOptions::new(\"save\", \"Save\", 240.);\n{set}    theme\n        .button_with_options(options, on_press)\n        .expect(\"valid button\")\n}}\n",
        import("surface_material", &names),
    )
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("set by cargo"));
    let mut modules = String::new();
    let mut html_text = String::from("pub static HTML: [&str; 400] = [\n");
    let mut html_fns = String::from(
        "#[cfg(not(target_arch = \"wasm32\"))]\npub static HTML_NODES: [fn() -> surface_material_html::Node<surface_material_html::Plain>; 400] = [\n",
    );
    let mut canvas_text = String::from("pub static CANVAS: [&str; 800] = [\n");
    let mut canvas_arms = String::new();
    let (mut h, mut c) = (0, 0);
    let file = |name: &str| format!("concat!(env!(\"OUT_DIR\"), \"/{name}.rs\")");
    for v in 0..5 {
        for s in 0..5 {
            for shape in 0..2 {
                for density in 0..4 {
                    for disabled in [false, true] {
                        let name = format!("html_{h}");
                        fs::write(
                            out.join(format!("{name}.rs")),
                            html(v, s, shape, density, disabled),
                        )
                        .unwrap();
                        writeln!(
                            modules,
                            "#[cfg(not(target_arch = \"wasm32\"))]\nmod {name} {{\n    include!({});\n}}",
                            file(&name)
                        )
                        .unwrap();
                        writeln!(html_text, "    include_str!({}),", file(&name)).unwrap();
                        writeln!(html_fns, "    {name}::save_button,").unwrap();
                        h += 1;
                    }
                }
            }
        }
    }
    // The order of `Controls::all`: disabled changes fastest, then theme.
    for v in 0..5 {
        for s in 0..5 {
            for shape in 0..2 {
                for density in 0..4 {
                    for dark in [false, true] {
                        for disabled in [false, true] {
                            let name = format!("canvas_{c}");
                            fs::write(
                                out.join(format!("{name}.rs")),
                                canvas(v, s, shape, density, dark, disabled),
                            )
                            .unwrap();
                            writeln!(modules, "mod {name} {{\n    include!({});\n}}", file(&name))
                                .unwrap();
                            writeln!(canvas_text, "    include_str!({}),", file(&name)).unwrap();
                            writeln!(canvas_arms, "        {c} => {name}::save_button(on_press),")
                                .unwrap();
                            c += 1;
                        }
                    }
                }
            }
        }
    }
    let all = format!(
        "{modules}{html_text}];\n{html_fns}];\n{canvas_text}];\npub fn canvas_call<M>(index: usize, on_press: M) -> surface_app::View<M> {{\n    match index {{\n{canvas_arms}        _ => unreachable!(\"no sample {{index}}\"),\n    }}\n}}\n"
    );
    fs::write(out.join("samples.rs"), all).unwrap();
}
