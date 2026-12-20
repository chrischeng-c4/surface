//! What a family module writes: pages built with the public builders, and the
//! cases that the runner measures on them.

// Some kinds, states and modes are for families that have no cases yet.
#![allow(dead_code)]

use std::{collections::BTreeSet, error::Error, fs, path::Path};

use serde_json::{json, Map, Value};
use surface_material_html::{render_node, Node, Plain};
use surface_material_tokens::typography::TypeRole;

/// One component family.
pub struct Family {
    pub name: &'static str,
    pub pages: Vec<Page>,
    pub cases: Vec<Value>,
}

impl Family {
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            pages: Vec::new(),
            cases: Vec::new(),
        }
    }

    /// Add a page that shows `nodes`, with `surface-elements.js`.
    pub fn page(&mut self, id: &'static str, nodes: &[Node<Plain>]) {
        self.push_page(id, nodes, true);
    }

    /// Add a page that runs no script, as the server sends it.
    pub fn page_without_script(&mut self, id: &'static str, nodes: &[Node<Plain>]) {
        self.push_page(id, nodes, false);
    }

    /// A page with extra CSS that puts the component in a place, for example
    /// at the edge of the window.
    pub fn page_with_css(&mut self, id: &'static str, css: &str, nodes: &[Node<Plain>]) {
        self.push_page(id, nodes, true);
        if let Some(page) = self.pages.last_mut() {
            page.body.insert_str(0, &format!("<style>{css}</style>"));
        }
    }

    fn push_page(&mut self, id: &'static str, nodes: &[Node<Plain>], script: bool) {
        self.pages.push(Page {
            id,
            body: nodes.iter().map(render_node).collect(),
            script,
        });
    }

    /// Add one case for each mode of `check`.
    pub fn check(&mut self, check: Check) {
        for mode in &check.modes {
            let mut case = json!({
                "id": check.id,
                "rule": check.rule.text,
                "planned": check.rule.planned,
                "page": check.page,
                "selector": check.selector,
                "state": check.state.name(),
                "mode": mode.json(),
                "expect": check.expect.json(),
            });
            if let Some(pseudo) = check.pseudo {
                case["pseudo"] = json!(pseudo);
            }
            if let Some(target) = &check.target {
                case["target"] = json!(target);
            }
            if !check.before.is_empty() {
                case["before"] = check.before.iter().map(Action::json).collect();
            }
            self.cases.push(case);
        }
    }
}

pub struct Page {
    id: &'static str,
    body: String,
    script: bool,
}

/// A row of a "Material rules" table. `planned` rules fail until the CSS of
/// issue 505 is in; `met` rules pass today and guard it.
#[derive(Clone, Copy)]
pub struct Rule {
    text: &'static str,
    planned: bool,
}

impl Rule {
    pub const fn planned(text: &'static str) -> Self {
        Self {
            text,
            planned: true,
        }
    }

    pub const fn met(text: &'static str) -> Self {
        Self {
            text,
            planned: false,
        }
    }
}

/// The interaction state of the target. The runner proves that it is reached.
#[derive(Clone, Copy, Default)]
pub enum State {
    #[default]
    Rest,
    /// The pointer is over the target.
    Hover,
    /// Keyboard focus, reached with Tab.
    Focus,
    FocusHover,
    /// The mouse button is held on the target.
    Pressed,
    /// The browser filled the target. Chrome DevTools forces it.
    Autofill,
}

impl State {
    fn name(self) -> &'static str {
        match self {
            Self::Rest => "rest",
            Self::Hover => "hover",
            Self::Focus => "focus",
            Self::FocusHover => "focus-hover",
            Self::Pressed => "pressed",
            Self::Autofill => "autofill",
        }
    }
}

/// How the page is shown. Start from [`LIGHT`] and change fields.
#[derive(Clone, Copy)]
pub struct Mode {
    pub dark: bool,
    /// Forced colors.
    pub forced: bool,
    pub rtl: bool,
    /// 390 px wide.
    pub narrow: bool,
    /// `data-sm-target="touch"`.
    pub touch: bool,
    /// `data-sm-density`.
    pub density: Option<i8>,
    /// Transitions and animations run, and the runner does not wait for them.
    pub motion: bool,
}

pub const LIGHT: Mode = Mode {
    dark: false,
    forced: false,
    rtl: false,
    narrow: false,
    touch: false,
    density: None,
    motion: false,
};
pub const DARK: Mode = Mode {
    dark: true,
    ..LIGHT
};
pub const FORCED_LIGHT: Mode = Mode {
    forced: true,
    ..LIGHT
};
pub const FORCED_DARK: Mode = Mode {
    forced: true,
    ..DARK
};
pub const RTL: Mode = Mode { rtl: true, ..LIGHT };
pub const NARROW: Mode = Mode {
    narrow: true,
    ..LIGHT
};
pub const TOUCH: Mode = Mode {
    touch: true,
    ..LIGHT
};
pub const DENSE: Mode = Mode {
    density: Some(-3),
    ..LIGHT
};

/// The modes of a color rule.
pub const SCHEMES: &[Mode] = &[LIGHT, DARK];
/// The modes of a forced colors rule.
pub const FORCED: &[Mode] = &[FORCED_LIGHT, FORCED_DARK];

impl Mode {
    fn json(&self) -> Value {
        let mut map = Map::new();
        map.insert(
            "scheme".into(),
            json!(if self.dark { "dark" } else { "light" }),
        );
        for (name, on) in [
            ("forced", self.forced),
            ("rtl", self.rtl),
            ("narrow", self.narrow),
            ("touch", self.touch),
            ("motion", self.motion),
        ] {
            if on {
                map.insert(name.into(), json!(true));
            }
        }
        if let Some(density) = self.density {
            map.insert("density".into(), json!(density));
        }
        Value::Object(map)
    }
}

/// Input before the check, for example to open something.
pub enum Action {
    Click(&'static str),
    /// A key that `scripts/lib/cdp.mjs` knows.
    Press(&'static str),
    /// Pause every animation at this time in ms (motion mode).
    Seek(u32),
    /// Change the window width, in px.
    Resize(u32),
}

impl Action {
    fn json(&self) -> Value {
        match self {
            Self::Click(selector) => json!({ "click": selector }),
            Self::Press(key) => json!({ "press": key }),
            Self::Seek(ms) => json!({ "seek": ms }),
            Self::Resize(width) => json!({ "resize": width }),
        }
    }
}

/// How a rectangle lies against another.
#[derive(Clone, Copy)]
pub enum Relation {
    Inside,
    /// Beside it, on the start side. Mirrors in right-to-left.
    Start,
    /// Beside it, on the end side. Mirrors in right-to-left.
    End,
    /// They do not overlap.
    Apart,
    CenteredInline,
    /// It starts at least 6 px past the center of the other, left to right:
    /// a badge that leaves the middle of its icon free.
    PastCenter,
    /// Physically left of the other, in every direction.
    LeftOf,
}

impl Relation {
    fn name(self) -> &'static str {
        match self {
            Self::Inside => "inside",
            Self::Start => "start",
            Self::End => "end",
            Self::Apart => "apart",
            Self::CenteredInline => "centered-inline",
            Self::PastCenter => "past-center",
            Self::LeftOf => "left-of",
        }
    }
}

/// What the runner measures. The kinds follow the table in the docs.
pub enum Expect {
    /// A length in px, within 0.5. `prop` is a CSS property, or `rect.width`
    /// or `rect.height`. `op` is `eq`, `min` or `max`.
    Length {
        prop: &'static str,
        px: f32,
        op: &'static str,
    },
    /// Size, line height, weight and tracking of a type role.
    Type(TypeRole),
    /// A color property against a CSS color, within 1 of 255. See [`role`].
    Color { prop: &'static str, value: String },
    /// Text color over the backgrounds of the ancestors.
    Contrast(f32),
    Position {
        relation: Relation,
        other: &'static str,
    },
    /// The element, grown by `margin` (a focus ring, a state layer), is inside
    /// the window and inside each ancestor that clips.
    Unclipped { margin: f32 },
    /// The element has no sideways scroll. Use `html` for the page.
    NoSidewaysScroll,
    /// The corners and center of the element, or of a `min` px box at its
    /// center, hit `control`, and one click runs `control` once.
    Hit {
        control: &'static str,
        min: Option<f32>,
    },
    /// Painted pixels at points of the element (0 to 1 in each direction), for
    /// what Chrome gives no computed style. Within 2 of 255.
    Pixels {
        points: &'static [(f32, f32)],
        value: String,
        differs: bool,
    },
    /// The pixels of the text of the element: mostly `fill`, with some `ink`.
    /// Chrome paints a backplate behind text in forced colors, which computed
    /// styles do not show.
    Glyphs {
        fill: &'static str,
        ink: &'static str,
    },
    /// Which way the symbol of an `<svg>` is painted: its pixels are compared
    /// with its path, as it is and flipped.
    Facing { mirrored: bool },
    /// The first character of the text is painted left of the last one.
    TextInOrder,
    /// The exact computed value of a property, for example an opacity.
    Style {
        prop: &'static str,
        equals: &'static str,
    },
    /// The element matches a selector, for example `:modal`.
    Matches(&'static str),
}

impl Expect {
    pub fn px(prop: &'static str, px: f32) -> Self {
        Self::Length { prop, px, op: "eq" }
    }

    pub fn at_least(prop: &'static str, px: f32) -> Self {
        Self::Length {
            prop,
            px,
            op: "min",
        }
    }

    pub fn color(prop: &'static str, value: impl Into<String>) -> Self {
        Self::Color {
            prop,
            value: value.into(),
        }
    }

    fn json(&self) -> Value {
        match self {
            Self::Length { prop, px, op } => {
                json!({ "kind": "length", "prop": prop, "px": px, "op": op })
            }
            Self::Type(role) => json!({ "kind": "type", "role": role.css_name() }),
            Self::Color { prop, value } => {
                json!({ "kind": "color", "prop": prop, "value": value })
            }
            Self::Contrast(min) => json!({ "kind": "contrast", "min": min }),
            Self::Position { relation, other } => {
                json!({ "kind": "position", "relation": relation.name(), "other": other })
            }
            Self::Unclipped { margin } => {
                json!({ "kind": "position", "relation": "unclipped", "margin": margin })
            }
            Self::NoSidewaysScroll => {
                json!({ "kind": "position", "relation": "no-sideways-scroll" })
            }
            Self::Hit { control, min } => {
                json!({ "kind": "hit", "control": control, "min": min })
            }
            Self::Pixels {
                points,
                value,
                differs,
            } => {
                json!({ "kind": "pixels", "points": points, "value": value, "differs": differs })
            }
            Self::Glyphs { fill, ink } => {
                json!({ "kind": "glyphs", "fill": fill, "ink": ink })
            }
            Self::Style { prop, equals } => {
                json!({ "kind": "style", "prop": prop, "equals": equals })
            }
            Self::Facing { mirrored } => json!({ "kind": "facing", "mirrored": mirrored }),
            Self::TextInOrder => json!({ "kind": "text-in-order" }),
            Self::Matches(selector) => json!({ "kind": "matches", "selector": selector }),
        }
    }
}

/// The color of a system color role, for example `inverse-primary`.
pub fn role(name: &str) -> String {
    format!("var(--md-sys-color-{name})")
}

/// A color role at an opacity, for example `on-surface` at 0.38.
pub fn role_at(name: &str, opacity: f32) -> String {
    format!(
        "color-mix(in srgb, {} {}%, transparent)",
        role(name),
        opacity * 100.0
    )
}

/// One rule checked on one selector, in one state, in some modes.
pub struct Check {
    rule: Rule,
    id: String,
    page: &'static str,
    selector: String,
    pseudo: Option<&'static str>,
    state: State,
    target: Option<String>,
    modes: Vec<Mode>,
    before: Vec<Action>,
    expect: Expect,
}

impl Check {
    /// At rest, in the light scheme.
    pub fn new(
        rule: Rule,
        id: impl Into<String>,
        page: &'static str,
        selector: impl Into<String>,
        expect: Expect,
    ) -> Self {
        Self {
            rule,
            id: id.into(),
            page,
            selector: selector.into(),
            pseudo: None,
            state: State::Rest,
            target: None,
            modes: vec![LIGHT],
            before: Vec::new(),
            expect,
        }
    }

    /// Read a pseudo element: `::before`, `::after` or `::backdrop`.
    pub fn pseudo(mut self, pseudo: &'static str) -> Self {
        self.pseudo = Some(pseudo);
        self
    }

    pub fn state(mut self, state: State) -> Self {
        self.state = state;
        self
    }

    /// The element that takes the state, when it is not the measured one.
    pub fn target(mut self, selector: impl Into<String>) -> Self {
        self.target = Some(selector.into());
        self
    }

    pub fn modes(mut self, modes: &[Mode]) -> Self {
        self.modes = modes.to_vec();
        self
    }

    pub fn before(mut self, action: Action) -> Self {
        self.before.push(action);
        self
    }
}

/// Write the pages and `cases.json`.
pub fn write(dir: &Path, families: &[Family]) -> Result<(), Box<dyn Error>> {
    let mut pages = Map::new();
    let mut ids = BTreeSet::new();
    for page in families.iter().flat_map(|family| &family.pages) {
        if !ids.insert(page.id) {
            return Err(format!("two pages have the id {}", page.id).into());
        }
        let html = format!(
            "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
             <style>body {{ margin: 0; padding: 16px; \
             background: var(--md-sys-color-surface); \
             color: var(--md-sys-color-on-surface); }}</style></head>\
             <body>{}</body></html>\n",
            page.body
        );
        fs::write(dir.join(format!("{}.html", page.id)), html)?;
        pages.insert(page.id.into(), json!({ "script": page.script }));
    }
    let families: Vec<Value> = families
        .iter()
        .map(|family| json!({ "name": family.name, "cases": family.cases }))
        .collect();
    let cases = json!({ "pages": pages, "families": families });
    fs::write(dir.join("cases.json"), format!("{cases:#}\n"))?;
    Ok(())
}
