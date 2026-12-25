//! The one template of a component page. It names no component: a story and
//! its `preview.rs` give everything that differs.

#[cfg(not(target_arch = "wasm32"))]
use std::fmt::Write as _;

#[cfg(not(target_arch = "wasm32"))]
use surface_material_html::{escape_html, render_node};
use surface_material_html::{Node, Plain};

#[cfg(not(target_arch = "wasm32"))]
use crate::meta::{Builder, Meta, Shown};
use crate::story::Story;
#[cfg(not(target_arch = "wasm32"))]
use crate::story::{Form, Forms};

/// The chosen value of each control of a story, and of the two controls that
/// the template adds.
///
/// A `preview.rs` reads a control by its ID:
///
/// ```
/// use surface_docs_site::{stories, template::Selection};
/// let story = stories::ALL[0];
/// let _ = Selection::of(story).chosen(story, story.controls[0].id);
/// ```
///
/// A read by position does not compile:
///
/// ```compile_fail,E0616
/// use surface_docs_site::{stories, template::Selection};
/// let story = stories::ALL[0];
/// let _ = Selection::of(story).values[0];
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    /// Private, so that a preview reads by ID with [`Selection::chosen`].
    values: Vec<usize>,
    pub density: usize,
    pub dark: bool,
}

/// Mixed radix, the last digit fastest, as the build script writes the code.
fn index(digits: impl Iterator<Item = (usize, usize)>) -> usize {
    digits.fold(0, |all, (value, count)| all * count + value)
}

impl Selection {
    /// One value for each control, in the order of the story.
    pub fn new(values: Vec<usize>, density: usize, dark: bool) -> Self {
        Self {
            values,
            density,
            dark,
        }
    }

    pub fn of(story: &Story) -> Self {
        Self {
            values: story.controls.iter().map(|c| c.default).collect(),
            density: 0,
            dark: false,
        }
    }

    fn controls<'a>(&'a self, story: &'a Story) -> impl Iterator<Item = (usize, usize)> + 'a {
        self.values
            .iter()
            .zip(story.controls)
            .map(|(value, control)| (*value, control.values.len()))
    }

    /// The chosen value of the control `id`, in any order of the story.
    ///
    /// # Panics
    ///
    /// When the story has no such control. The build checks `preview.rs`.
    pub fn chosen(&self, story: &Story, id: &str) -> usize {
        let at = story.controls.iter().position(|control| control.id == id);
        let at = at.unwrap_or_else(|| panic!("{}: no control {id}", story.family));
        self.values[at]
    }

    /// The index of the HTML sample. The theme is CSS, so it is not in it.
    pub fn html_index(&self, story: &Story) -> usize {
        index(self.controls(story).chain([(self.density, 4)]))
    }

    pub fn canvas_index(&self, story: &Story) -> usize {
        index(
            self.controls(story)
                .chain([(self.density, 4), (usize::from(self.dark), 2)]),
        )
    }

    /// The key of the preview of these values.
    pub fn preview_key(&self) -> String {
        let values: Vec<String> = self.values.iter().map(usize::to_string).collect();
        values.join("|")
    }

    /// The key of the code of one combination.
    pub fn key(&self) -> String {
        format!(
            "{}|{}|{}",
            self.preview_key(),
            self.density,
            usize::from(self.dark)
        )
    }

    /// Every combination of the controls, density and theme.
    pub fn all(story: &Story) -> Vec<Self> {
        let mut values: Vec<Vec<usize>> = vec![Vec::new()];
        for control in story.controls {
            values = values
                .iter()
                .flat_map(|head| {
                    (0..control.values.len()).map(move |value| {
                        let mut next = head.clone();
                        next.push(value);
                        next
                    })
                })
                .collect();
        }
        values
            .iter()
            .flat_map(|values| {
                (0..4).flat_map(move |density| {
                    [false, true].map(|dark| Self {
                        values: values.clone(),
                        density,
                        dark,
                    })
                })
            })
            .collect()
    }
}

/// A state card: a picture with some controls set.
pub struct State {
    pub name: &'static str,
    pub note: &'static str,
    /// A class that forces a look, or nothing.
    pub class: &'static str,
    /// Control id and value, for the controls that differ from the default.
    pub set: &'static [(&'static str, usize)],
}

impl State {
    pub const fn new(
        name: &'static str,
        note: &'static str,
        set: &'static [(&'static str, usize)],
    ) -> Self {
        Self {
            name,
            note,
            class: "",
            set,
        }
    }

    /// The card forces a look with `class`.
    pub const fn forced(mut self, class: &'static str) -> Self {
        self.class = class;
        self
    }
}

/// The size table of a component.
pub struct Sizes {
    pub label: &'static str,
    pub intro: &'static str,
    pub head: &'static [&'static str],
    pub rows: Vec<Vec<String>>,
    /// The control whose values are the rows, in order.
    pub control: Option<&'static str>,
    /// Markup.
    pub note: String,
}

impl Sizes {
    /// Fixed sizes: one row for each name and token. `file` holds the tokens.
    pub fn fixed(
        label: &'static str,
        intro: &'static str,
        file: &str,
        measures: &[(&str, f32)],
    ) -> Self {
        Self {
            label,
            intro,
            head: &["Measure", "dp"],
            rows: measures
                .iter()
                .map(|(name, value)| vec![(*name).to_owned(), value.to_string()])
                .collect(),
            control: None,
            note: format!("Numbers from <span class=\"mono\">{file}</span>."),
        }
    }
}

/// The line below the previews.
pub struct Facts {
    /// `{h}` stands for the height that the page measures in HTML.
    pub text: String,
    /// The height to show without a script.
    pub height: f32,
}

/// A component that opens over the page. The canvas has no divider and no
/// pair row when its scene has no fixed component.
pub struct Overlay {
    /// The open form of each HTML combination, shown without a script.
    pub open: fn(usize) -> Node<Plain>,
    /// What opens the component, when it holds no trigger of its own.
    pub trigger: Option<fn(&Selection) -> Node<Plain>>,
    /// What the HTML output view says about that trigger.
    pub trigger_note: &'static str,
}

/// The words of one page that only the site needs.
pub struct PageText {
    pub title: &'static str,
    /// The native element of the HTML version, such as `<button>`.
    pub element: &'static str,
    /// Markup below the HTML preview, instead of the line about `element`.
    pub html_note: &'static str,
    /// Markup below each preview.
    pub canvas_note: &'static str,
    pub canvas_label: &'static str,
    pub code_intro: &'static str,
    pub states_intro: &'static str,
    pub states: &'static [State],
    /// The controls that the state cards take from the page. The cards hold
    /// every other control at its default, or at the value that they set.
    pub follow: &'static [&'static str],
    /// The text that the fields of the state cards hold, or nothing.
    pub card_value: &'static str,
    /// Style rules for the state cards.
    pub css: &'static str,
    pub sizes: Option<fn() -> Sizes>,
    pub facts: Option<fn(&Selection) -> Facts>,
    pub overlay: Option<Overlay>,
}

impl PageText {
    /// A page with a title and no optional part.
    pub const fn new(title: &'static str) -> Self {
        Self {
            title,
            element: "",
            html_note: "",
            canvas_note: "",
            canvas_label: "",
            code_intro: "Follows the controls above.",
            states_intro: "",
            states: &[],
            follow: &[],
            card_value: "",
            css: "",
            sizes: None,
            facts: None,
            overlay: None,
        }
    }
}

/// One story and what the build made of it.
#[cfg(not(target_arch = "wasm32"))]
pub struct Demo {
    pub story: &'static Story,
    pub meta: &'static Meta,
    pub text: &'static PageText,
    /// The code of each HTML and canvas combination.
    pub html: &'static [&'static str],
    pub canvas: &'static [&'static str],
    pub node: Option<fn(usize) -> Node<Plain>>,
}

#[cfg(not(target_arch = "wasm32"))]
mod page {
    use super::*;

    const DENSITIES: [(&str, &str); 4] = [
        ("0", "Standard, 0 dp"),
        ("-1", "Comfortable, -4 dp"),
        ("-2", "Compact, -8 dp"),
        ("-3", "Dense, -12 dp"),
    ];
    /// More controls than this take the full width, above the previews.
    const SIDE_CONTROLS: usize = 7;

    impl Demo {
        pub(super) fn markup(&self, selection: &Selection) -> Option<String> {
            let node = self.node?(selection.html_index(self.story));
            Some(render_node(&node))
        }

        /// The markup of the HTML preview: the trigger of an overlay, then
        /// the component.
        fn preview(&self, selection: &Selection) -> Option<String> {
            let component = self.markup(selection)?;
            let overlay = self.text.overlay.as_ref();
            let Some(trigger) = overlay.and_then(|overlay| overlay.trigger) else {
                return Some(component);
            };
            let trigger = render_node(&trigger(selection));
            Some(format!("<div class=\"ovtrig\">{trigger}</div>{component}"))
        }

        /// The text of the HTML output view: what a server writes for these
        /// values, over lines. Without the parts of the preview that are only
        /// for the site, so the trigger of an overlay takes the density that
        /// the site's wrapper has on the preview.
        pub(crate) fn html_view(&self, selection: &Selection) -> Option<String> {
            let component = self.markup(selection)?;
            let trigger = self.text.overlay.as_ref().and_then(|o| o.trigger);
            let mut view = String::new();
            if let Some(trigger) = trigger {
                view = render_node(&trigger(selection));
                if selection.density != 0 && self.density_target().is_some() {
                    let at = view.find('>').expect("a start tag");
                    let level = DENSITIES[selection.density].0;
                    view.insert_str(at, &format!(" data-sm-density=\"{level}\""));
                }
            }
            view.push_str(&component);
            Some(crate::markup::format(&view))
        }

        /// The view and its note, below the Rust code of the HTML version.
        fn markup_view(&self, default: &Selection) -> String {
            let Some(text) = self.html_view(default) else {
                return String::new();
            };
            let submits = Selection::all(self.story)
                .iter()
                .filter(|s| s.density == 0 && !s.dark)
                .filter_map(|s| self.preview(s))
                .any(|markup| markup.contains(" type=\"submit\""));
            let submit = if submits {
                " Buttons and menu entries have <span class=\"mono\">type=\"submit\"</span>: in a form they send it, so use <span class=\"mono\">type=\"button\"</span> where you do not want that."
            } else {
                ""
            };
            let trigger = self
                .text
                .overlay
                .as_ref()
                .filter(|overlay| overlay.trigger.is_some())
                .map_or_else(String::new, |overlay| format!(" {}", overlay.trigger_note));
            format!(
                "<details class=\"htmlout\"><summary>HTML output</summary>\n<p class=\"cap first\">This is the HTML that the builder writes for the values above. Your page also needs <span class=\"mono\">surface-material.css</span> and <span class=\"mono\">surface-elements.js</span>. The IDs, names and texts are examples; each ID must be unique on your page.{submit} Light or dark follows <span class=\"mono\">color-scheme</span>. The markup can change between versions before 1.0.{trigger} <a href=\"{}/blob/main/docs/consuming.md#use-the-html-without-rust\">Use without Rust</a></p>\n<div class=\"codehead end\">{}</div>\n<pre class=\"code\" tabindex=\"0\"><code id=\"code-markup\">{}</code></pre></details>\n",
                crate::pages::REPO,
                button("copy-markup", "code-markup", "Copy HTML"),
                escape_html(&text),
            )
        }

        /// The preview as the page holds it. A script cannot open an overlay
        /// when it is off, so the open form is there instead. It is inside
        /// `<noscript>`, because the element script would make it modal.
        fn served(&self, selection: &Selection) -> String {
            let preview = self.preview(selection).unwrap_or_default();
            let Some(overlay) = &self.text.overlay else {
                return preview;
            };
            let open = render_node(&(overlay.open)(selection.html_index(self.story)));
            format!(
                "<div class=\"ovjs\">{preview}</div><noscript><style>.ovjs{{display:none}}</style>{}</noscript>",
                renamed(&open, "open")
            )
        }

        fn html_form(&self) -> bool {
            self.story.forms.has(Form::Html)
        }

        fn canvas_form(&self) -> bool {
            self.story.forms.has(Form::Canvas)
        }

        /// The class of the element that carries the density, as a selector.
        pub(super) fn density_target(&self) -> Option<String> {
            let dense = Selection {
                density: 1,
                ..Selection::of(self.story)
            };
            let markup = self.markup(&dense)?;
            let at = markup.find(" data-sm-density=")?;
            let tag = &markup[markup[..at].rfind('<')?..];
            let class = tag.split("class=\"").nth(1)?;
            let class = class.split([' ', '"']).next()?;
            Some(format!(".{class}"))
        }
    }

    fn slug(label: &str) -> String {
        label.to_lowercase().replace(' ', "-")
    }

    fn option(
        control: &str,
        value: &str,
        index: usize,
        label: &str,
        on: bool,
        more: &str,
    ) -> String {
        format!("<button type=\"button\" class=\"opt\" data-control=\"{control}\" data-value=\"{value}\" data-index=\"{index}\" aria-pressed=\"{on}\"{more} disabled>{label}</button>")
    }

    fn group(id: &str, label: &str, only: Option<Form>, options: &str, hint: &str) -> String {
        let only = only.map_or_else(String::new, |form| {
            format!("<span class=\"only\">{} only</span>", form.name())
        });
        format!("<div class=\"cg\"><span class=\"tl\" id=\"c-{id}\">{label}{only}</span><div class=\"seg\" role=\"group\" aria-labelledby=\"c-{id}\">{options}</div>{hint}</div>")
    }

    fn controls(demo: &Demo) -> String {
        let mut out = String::new();
        for control in demo.story.controls {
            let labels: Vec<&str> = control.values.iter().map(|v| v.label).collect();
            // Off and On are one button that stays pressed.
            let options = if labels == ["Off", "On"] {
                option(
                    control.id,
                    "on",
                    1,
                    control.label,
                    control.default == 1,
                    " data-toggle",
                )
            } else {
                labels
                    .iter()
                    .enumerate()
                    .map(|(i, label)| {
                        option(control.id, &slug(label), i, label, i == control.default, "")
                    })
                    .collect()
            };
            out += &group(control.id, control.label, control.form, &options, "");
        }
        let densities: String = DENSITIES
            .iter()
            .enumerate()
            .map(|(i, (level, hint))| {
                let hint = format!(" data-hint=\"{hint}\"");
                option("density", level, i, level, i == 0, &hint)
            })
            .collect();
        let hint = format!(
            "<p class=\"cap hint\" id=\"density-hint\">{}</p>",
            DENSITIES[0].1
        );
        out += &group("density", "Density", None, &densities, &hint);
        let themes = option("theme", "light", 0, "Light", true, "")
            + &option("theme", "dark", 1, "Dark", false, "");
        out += &group("theme", "Theme", None, &themes, "");
        out
    }

    fn pane_head(title: &str, krate: &str) -> String {
        format!("<figure class=\"pane\"><figcaption class=\"ph\"><strong>{title}</strong><span class=\"mono\">{krate}</span></figcaption>")
    }

    fn native(element: &str) -> String {
        if element.is_empty() {
            return String::new();
        }
        let element = element.replace('<', "&lt;").replace('>', "&gt;");
        format!("Native <span class=\"mono\">{element}</span>. Works with JavaScript off.")
    }

    fn try_section(demo: &Demo) -> String {
        let story = demo.story;
        let default = Selection::of(story);
        let only = story.controls.iter().any(|c| c.form.is_some());
        let intro = match story.forms {
            Forms::Both if only => {
                "Each control changes both versions, unless it is marked for one form.".to_owned()
            }
            Forms::Both => "Each control changes both versions.".to_owned(),
            Forms::Only(form, _) => format!("This page has the {} version only.", form.name()),
        };
        let why = match story.forms {
            Forms::Both => String::new(),
            Forms::Only(form, reason) => format!(
                " This page shows the {} version only, because {}.",
                form.name(),
                reason.trim_end_matches('.')
            ),
        };
        let overlay = if demo.text.overlay.is_some() {
            " ov"
        } else {
            ""
        };
        let mut panes = String::new();
        if demo.html_form() {
            let target = demo
                .density_target()
                .map_or_else(String::new, |t| format!(" data-density=\"{t}\""));
            write!(
                panes,
                "{}<div class=\"m3 pbody{overlay}\" id=\"html-preview\"{target}>{}</div>\n<p class=\"pnote\"><span>{}{why}</span></p></figure>",
                pane_head("HTML", "surface-material-html"),
                demo.served(&default),
                if demo.text.html_note.is_empty() {
                    native(demo.text.element)
                } else {
                    demo.text.html_note.to_owned()
                },
            )
            .unwrap();
        }
        if demo.canvas_form() {
            write!(
                panes,
                "{}<div class=\"m3 pbody{overlay}\">{}</div>\n<p class=\"pnote\"><span>{}{why}</span></p></figure>",
                pane_head("WebGPU canvas", "surface-material"),
                gpu_pane("gpu-pane", "", "{wasm}", demo.text.canvas_label),
                demo.text.canvas_note,
            )
            .unwrap();
        }
        let facts = demo.text.facts.map_or_else(String::new, |facts| {
            let facts = facts(&default);
            format!(
                "<p class=\"facts\" role=\"status\" aria-live=\"polite\" id=\"facts\">{}</p>",
                escape_html(&facts.text.replace("{h}", &facts.height.to_string()))
            )
        });
        let many = if story.controls.len() + 2 > SIDE_CONTROLS {
            " many"
        } else {
            ""
        };
        let one = if matches!(story.forms, Forms::Both) {
            ""
        } else {
            " one"
        };
        // The height that the scene of an overlay asks for. The page script
        // sets it again for the controls and the width.
        let height = demo
            .text
            .overlay
            .as_ref()
            .and_then(|_| crate::demos::layout(story.family, &default, 360.))
            .map_or_else(String::new, |layout| {
                format!(" style=\"--ov:{}px\"", layout.height)
            });
        format!(
            "<section class=\"sec\" aria-labelledby=\"try\">\n<div class=\"sec-head\"><h2 id=\"try\">Try it</h2><p>{intro}</p></div>\n<div class=\"card pg{many}\" data-family=\"{}\" data-code=\"../assets/{}-code.json\">\n<div class=\"ctl\">{}</div>\n<div class=\"pv\">\n<div class=\"panes{one}\"{height}>\n{panes}\n</div>\n{facts}\n</div>\n</div>\n</section>\n",
            story.family,
            story.family,
            controls(demo),
        )
    }

    /// `markup` with `suffix` at the end of each ID and of each reference to
    /// one, so that it can stand beside the same component.
    fn renamed(markup: &str, suffix: &str) -> String {
        let mut out = markup.to_owned();
        for name in [
            " id=\"",
            " for=\"",
            " aria-controls=\"",
            " aria-labelledby=\"",
            " aria-describedby=\"",
        ] {
            let mut parts = out.split(name);
            let mut next = parts.next().unwrap_or_default().to_owned();
            for part in parts {
                let (value, rest) = part.split_once('"').expect("a closing quote");
                let value: Vec<String> = value
                    .split(' ')
                    .map(|id| format!("{id}-{suffix}"))
                    .collect();
                write!(next, "{name}{}\"{rest}", value.join(" ")).unwrap();
            }
            out = next;
        }
        // Radio inputs with one name outside a form are one group.
        let mut parts = out.split("<input ");
        let mut named = parts.next().unwrap_or_default().to_owned();
        for part in parts {
            let end = part.find('>').expect("a closed tag");
            let mut tag = part[..end].to_owned();
            if tag.contains("type=\"radio\"") {
                if let Some(at) = tag.find("name=\"") {
                    let from = at + "name=\"".len();
                    let to = from + tag[from..].find('"').expect("a closing quote");
                    tag.insert_str(to, &format!("-{suffix}"));
                }
            }
            write!(named, "<input {tag}{}", &part[end..]).unwrap();
        }
        named
    }

    /// The markup of a state card: its IDs do not repeat the live ones, and
    /// nothing in it takes the Tab key.
    fn picture(markup: &str, suffix: &str, class: &str) -> String {
        // What the component already puts in the Tab order, such as a panel.
        let mut out = renamed(markup, suffix).replace(" tabindex=\"0\"", " tabindex=\"-1\"");
        for tag in ["<button", "<input", "<a ", "<select", "<textarea"] {
            let mut parts = out.split(tag);
            let mut next = parts.next().unwrap_or_default().to_owned();
            for part in parts {
                let attributes = part.split('>').next().unwrap_or_default();
                if attributes.contains(" tabindex=") {
                    write!(next, "{tag}{part}").unwrap();
                } else {
                    write!(next, "{} tabindex=\"-1\" {part}", tag.trim_end()).unwrap();
                }
            }
            out = next;
        }
        if !class.is_empty() {
            // The first control of the picture takes the forced look.
            if let Some(tag) = out.find("tabindex=\"-1\"") {
                if let Some(start) = out[tag..].find("class=\"") {
                    let start = tag + start + "class=\"".len();
                    let end = start + out[start..].find('"').expect("a closing quote");
                    out.insert_str(end, &format!(" {class}"));
                }
            }
        }
        out
    }

    fn states(demo: &Demo) -> String {
        if demo.text.states.is_empty() || !demo.html_form() {
            return String::new();
        }
        let at = |id: &str| {
            demo.story
                .controls
                .iter()
                .position(|control| control.id == id)
                .unwrap_or_else(|| panic!("{}: no control {id}", demo.story.family))
        };
        let cards: String = demo
            .text
            .states
            .iter()
            .filter_map(|state| {
                let mut selection = Selection::of(demo.story);
                for (id, value) in state.set {
                    selection.values[at(id)] = *value;
                }
                let set: Vec<String> = demo
                    .story
                    .controls
                    .iter()
                    .enumerate()
                    .filter(|(_, control)| !demo.text.follow.contains(&control.id))
                    .map(|(i, _)| format!("{i}:{}", selection.values[i]))
                    .collect();
                let key = slug(state.name);
                let mut markup = picture(&demo.markup(&selection)?, &key, state.class);
                let mut value = String::new();
                if !demo.text.card_value.is_empty() {
                    markup = with_value(&markup, demo.text.card_value);
                    value = format!(" data-value=\"{}\"", escape_html(demo.text.card_value));
                }
                Some(format!(
                    "<div class=\"stc\" data-state=\"{key}\" data-class=\"{}\" data-set=\"{}\"{value}><span class=\"stl\">{}</span><div class=\"stp\">{markup}</div><span class=\"sted\">{}</span></div>",
                    state.class,
                    set.join(" "),
                    state.name,
                    escape_html(state.note),
                ))
            })
            .collect();
        format!(
            "<section class=\"sec\" aria-labelledby=\"states\">\n<div class=\"sec-head\"><h2 id=\"states\">States</h2><p>{}</p></div>\n<div class=\"m3 card statesrow\">{cards}</div>\n</section>\n",
            demo.text.states_intro
        )
    }

    /// `markup` with `text` as the value of each text input. An input keeps
    /// one `value` attribute: the one that it has is set.
    pub fn with_value(markup: &str, text: &str) -> String {
        // The types of an input that holds text. One with no type does too.
        const TEXT: [&str; 7] = [
            "text", "email", "password", "search", "tel", "url", "number",
        ];
        const VALUE: &str = " value=\"";
        let value = escape_html(text);
        let mut parts = markup.split("<input ");
        let mut out = parts.next().unwrap_or_default().to_owned();
        for part in parts {
            let end = part.find('>').expect("a closed tag");
            let mut tag = format!(" {}", &part[..end]);
            let holds_text = !tag.contains(" type=\"")
                || TEXT
                    .iter()
                    .any(|kind| tag.contains(&format!(" type=\"{kind}\"")));
            if holds_text {
                match tag.find(VALUE) {
                    Some(at) => {
                        let from = at + VALUE.len();
                        let to = from + tag[from..].find('"').expect("a closing quote");
                        tag.replace_range(from..to, &value);
                    }
                    None => tag.insert_str(0, &format!("{VALUE}{value}\"")),
                }
            }
            write!(out, "<input{tag}{}", &part[end..]).unwrap();
        }
        out
    }

    pub fn copy_button(id: &str, target: &str) -> String {
        button(id, target, "Copy")
    }

    fn button(id: &str, target: &str, label: &str) -> String {
        format!("<button class=\"copy\" type=\"button\" id=\"{id}\" data-copy=\"#{target}\" disabled><svg width=\"16\" height=\"16\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><rect x=\"9\" y=\"9\" width=\"12\" height=\"12\" rx=\"2\"/><path d=\"M5 15V5a2 2 0 0 1 2-2h10\"/></svg><span>{label}</span></button>")
    }

    fn code(demo: &Demo) -> String {
        let default = Selection::of(demo.story);
        let cards: String = [
            (Form::Html, "HTML", "html", "and the preview shows what it returns"),
            (Form::Canvas, "WebGPU canvas", "canvas", "and the canvas preview calls it"),
        ]
        .into_iter()
        .filter(|(form, ..)| demo.story.forms.has(*form))
        .map(|(form, title, id, preview)| {
            let text = match form {
                Form::Html => demo.html[default.html_index(demo.story)],
                Form::Canvas => demo.canvas[default.canvas_index(demo.story)],
            };
            // More than one when a control value replaces the builder call.
            let shown: Vec<&Shown> = demo
                .meta
                .shown
                .iter()
                .filter(|shown| shown.form == form)
                .collect();
            let builder = shown.first().map_or_else(String::new, |first| {
                let names: Vec<String> = shown
                    .iter()
                    .map(|shown| format!("<span class=\"mono\">{}</span>", shown.name))
                    .collect();
                format!(
                    " {} {} <span class=\"mono\">{}</span>.",
                    names.join(" and "),
                    if shown.len() > 1 { "return" } else { "returns" },
                    escape_html(first.returns)
                )
            });
            let view = match form {
                Form::Html => demo.markup_view(&default),
                Form::Canvas => String::new(),
            };
            format!(
                "<article class=\"card\"><div class=\"codehead\"><h3>{title}</h3>{}</div>\n<pre class=\"code\" tabindex=\"0\"><code id=\"code-{id}\">{}</code></pre>\n<p class=\"cap\">The build compiles this function, {preview}.{builder}</p>{view}</article>\n",
                copy_button(&format!("copy-{id}"), &format!("code-{id}")),
                escape_html(text),
            )
        })
        .collect();
        format!(
            "<section class=\"sec\" aria-labelledby=\"code\">\n<div class=\"sec-head\"><h2 id=\"code\">Rust code</h2><p>{}</p></div>\n<div class=\"grid2\">\n{cards}</div>\n</section>\n",
            demo.text.code_intro
        )
    }

    fn sizes(demo: &Demo) -> String {
        let Some(sizes) = demo.text.sizes else {
            return String::new();
        };
        let sizes = sizes();
        let marked = sizes.control.and_then(|id| {
            let control = demo.story.controls.iter().find(|c| c.id == id)?;
            Some((id, control.default))
        });
        let numeric = |column: usize| {
            sizes
                .rows
                .iter()
                .all(|row| row[column].parse::<f32>().is_ok())
        };
        let class = |column: usize| if numeric(column) { " class=\"n\"" } else { "" };
        let head: String = sizes
            .head
            .iter()
            .enumerate()
            .map(|(i, name)| format!("<th{}>{name}</th>", class(i)))
            .collect();
        let rows: String = sizes
            .rows
            .iter()
            .enumerate()
            .map(|(at, row)| {
                let current = marked.is_some_and(|(_, value)| value == at);
                let cells: String = row
                    .iter()
                    .enumerate()
                    .map(|(i, cell)| {
                        let mark = match marked {
                            Some(_) if i == 0 => format!(
                                "<span class=\"mark\">{}</span>",
                                if current { " (current)" } else { "" }
                            ),
                            _ => String::new(),
                        };
                        format!("<td{}>{}{mark}</td>", class(i), escape_html(cell))
                    })
                    .collect();
                let attrs = match marked {
                    Some(_) if current => format!(" data-row=\"{at}\" class=\"cur\""),
                    Some(_) => format!(" data-row=\"{at}\""),
                    None => String::new(),
                };
                format!("<tr{attrs}>{cells}</tr>")
            })
            .collect();
        let width = if sizes.head.len() > 4 { "" } else { " fixed" };
        let control = marked.map_or_else(String::new, |(id, _)| format!(" data-sizes=\"{id}\""));
        format!(
            "<section class=\"sec\" aria-labelledby=\"sizes\">\n<div class=\"sec-head\"><h2 id=\"sizes\">Sizes</h2><p>{}</p></div>\n<div class=\"scrollbox{width}\" tabindex=\"0\"><table class=\"tbl\"{control} aria-label=\"{}\"><thead><tr>{head}</tr></thead><tbody>{rows}</tbody></table></div>\n<p class=\"cap\">{}</p>\n</section>\n",
            sizes.intro, sizes.label, sizes.note
        )
    }

    fn usage(demo: &Demo) -> String {
        let Some(doc) = &demo.meta.doc else {
            return String::new();
        };
        format!(
            "<section class=\"sec\" aria-labelledby=\"usage\">\n<div class=\"sec-head\"><h2 id=\"usage\">Usage and accessibility</h2><p><span class=\"only lead\">HTML only</span> This text is for the HTML version. From <span class=\"mono\">{}</span>.</p></div>\n<div class=\"grid2\">\n<article class=\"card\"><h3>Usage</h3>\n{}</article>\n<article class=\"card\"><h3>Accessibility</h3>\n{}</article>\n</div>\n</section>\n",
            doc.path, doc.usage, doc.accessibility
        )
    }

    fn others(builders: &[Builder]) -> String {
        if builders.is_empty() {
            return String::new();
        }
        let rows: String = builders
            .iter()
            .map(|builder| {
                let file = builder.file.rsplit('/').next().unwrap_or(builder.file);
                format!(
                    "<tr><td class=\"mono\"><strong>{}</strong></td><td>{}</td><td>{}</td><td class=\"mono ty\"><a href=\"{}/blob/main/{}\">{file}</a></td></tr>",
                    builder.name,
                    builder.form.name(),
                    builder.doc,
                    crate::pages::REPO,
                    builder.file
                )
            })
            .collect();
        format!(
            "<h3 class=\"subh\" id=\"others\">Other builders</h3><p class=\"cap\" style=\"margin:0 0 10px\">The previews and the code above use one builder for each form. These public functions take the same option types.</p>\n<div class=\"scrollbox\" tabindex=\"0\" role=\"region\" aria-labelledby=\"others\"><table class=\"tbl\" style=\"min-width:760px\"><thead><tr><th>Builder</th><th>Form</th><th>First sentence of its doc comment</th><th>File</th></tr></thead><tbody>{rows}</tbody></table></div>\n"
        )
    }

    fn options(demo: &Demo) -> String {
        if demo.meta.rows.is_empty() {
            return String::new();
        }
        let cell = |ty: Option<&str>| match ty {
            Some(ty) => format!("<td class=\"mono ty\">{}</td>", escape_html(ty)),
            None => "<td class=\"no\">-</td>".to_owned(),
        };
        let rows: String = demo
            .meta
            .rows
            .iter()
            .map(|row| {
                format!(
                    "<tr><td class=\"mono\"><strong>{}</strong></td>{}{}<td>{}</td></tr>",
                    row.name,
                    cell(row.canvas),
                    cell(row.html),
                    row.doc
                )
            })
            .collect();
        format!(
            "<section class=\"sec\" aria-labelledby=\"opts\">\n<div class=\"sec-head\"><h2 id=\"opts\">Options</h2><p>Read from the source of both crates. \"-\" means that the form has no such option, or that the source has no comment.</p></div>\n<div class=\"scrollbox\" tabindex=\"0\" role=\"region\" aria-labelledby=\"opts\"><table class=\"tbl opts\" style=\"min-width:860px\"><thead><tr><th>Option</th><th>Canvas type</th><th>HTML type</th><th>Doc comment</th></tr></thead><tbody>{rows}</tbody></table></div>\n{}</section>\n",
            others(demo.meta.builders)
        )
    }

    /// One inert preview for each set of values. The page script sets density
    /// and theme on them.
    fn templates(demo: &Demo) -> String {
        Selection::all(demo.story)
            .iter()
            .filter(|s| s.density == 0 && !s.dark)
            .filter_map(|selection| {
                Some(format!(
                    "<template data-preview=\"{}\">{}</template>\n",
                    selection.preview_key(),
                    demo.preview(selection)?
                ))
            })
            .collect()
    }

    /// The parts of a component page below its head. `{wasm}` stands for the
    /// wasm module of the canvas. A part without a source is left out.
    pub fn component(demo: &Demo) -> String {
        try_section(demo)
            + &states(demo)
            + &code(demo)
            + &sizes(demo)
            + &usage(demo)
            + &options(demo)
            + &templates(demo)
    }

    /// A canvas with its two fallbacks.
    pub fn gpu_pane(id: &str, class: &str, wasm: &str, label: &str) -> String {
        let canvas = if id == "gpu-pane" {
            "gpu-canvas"
        } else {
            "home-canvas"
        };
        format!(
            r#"<div class="gpu {class}" id="{id}" data-gpu="loading" data-wasm="{wasm}">
<canvas id="{canvas}" aria-label="{label}"></canvas>
<div class="nogpu" id="no-webgpu-{canvas}" role="status" hidden><svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" style="flex:none"><path d="M10.3 3.9L2.4 18a2 2 0 0 0 1.7 3h15.8a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z"/><path d="M12 9v4"/><path d="M12 17h.01"/></svg><div><strong>WebGPU is not available</strong><p>WebGPU is unavailable. Use a browser with WebGPU on HTTPS or localhost.</p><p>The HTML version and the rest of this page work.</p></div></div>
<noscript><style>#{canvas}{{display:none}}</style><p class="noscript">JavaScript is off, so there is no canvas and the controls do nothing. The HTML version works.</p></noscript>
</div>"#
        )
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use page::{component, copy_button, gpu_pane, with_value};
