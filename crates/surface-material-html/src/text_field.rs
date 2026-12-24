//! Material 3 Outlined and Filled HTML text field components.

use std::borrow::Cow;

use surface_material_tokens::Density;
use unicode_segmentation::UnicodeSegmentation;

use crate::host::Host;
use crate::icon::{icon_node, IconSource};
use crate::live::{first, Bindings, Live, SupportOptions};
use crate::node::{is_valid_id, Element, Event, Node};

/// Visual container style of a Material 3 text field.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextFieldAppearance {
    #[default]
    Outlined,
    Filled,
}

impl TextFieldAppearance {
    fn class_name(self) -> &'static str {
        match self {
            Self::Outlined => "sm-text-field--outlined",
            Self::Filled => "sm-text-field--filled",
        }
    }
}

/// Editing mode of a text field.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextFieldEditability {
    #[default]
    Editable,
    ReadOnly,
    Disabled,
}

/// HTML `<input type="...">` kind for single-line text fields.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextFieldKind {
    #[default]
    Text,
    Email,
    Password,
    Search,
    Tel,
    Url,
    Number,
}

impl TextFieldKind {
    fn input_type(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Email => "email",
            Self::Password => "password",
            Self::Search => "search",
            Self::Tel => "tel",
            Self::Url => "url",
            Self::Number => "number",
        }
    }
}

/// Single-line `<input>` or multi-line `<textarea>` sizing behavior.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextFieldLines {
    #[default]
    SingleLine,
    /// Multi-line `<textarea>` with a fixed number of visible rows (at least 1).
    Multiline(usize),
    /// Auto-growing `<textarea rows="1">` using `field-sizing: content` with JS fallback.
    Grow,
}

impl TextFieldLines {
    /// Convenience alias for [`Self::Multiline`].
    pub const fn fixed_rows(rows: usize) -> Self {
        Self::Multiline(rows)
    }
}

/// Passive prefix or suffix text beside the input, with an accessible spoken form.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextFieldAffix<'a> {
    pub visual: &'a str,
    pub spoken_name: &'a str,
}

impl<'a> TextFieldAffix<'a> {
    pub const fn new(visual: &'a str, spoken_name: &'a str) -> Self {
        Self {
            visual,
            spoken_name,
        }
    }
}

/// Optional visual adornments inside the text field face.
#[non_exhaustive]
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct TextFieldAdornments<'a> {
    pub leading_icon: Option<IconSource>,
    pub trailing_icon: Option<IconSource>,
    pub prefix: Option<TextFieldAffix<'a>>,
    pub suffix: Option<TextFieldAffix<'a>>,
}

impl<'a> TextFieldAdornments<'a> {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Soft grapheme-cluster character counter options.
///
/// The limit is soft: no HTML `maxlength` attribute is written because browsers
/// count UTF-16 code units instead of grapheme clusters.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextFieldCounterOptions<'a> {
    pub max_graphemes: usize,
    pub over_limit_error: Option<&'a str>,
}

impl<'a> TextFieldCounterOptions<'a> {
    pub const fn new(max_graphemes: usize) -> Self {
        Self {
            max_graphemes,
            over_limit_error: None,
        }
    }

    pub const fn over_limit_error(mut self, message: &'a str) -> Self {
        self.over_limit_error = Some(message);
        self
    }
}

/// Options for a Material 3 HTML text field.
#[non_exhaustive]
pub struct TextFieldOptions<'a, H: Host> {
    pub id: &'a str,
    pub name: &'a str,
    pub label: &'a str,
    pub value: &'a str,
    pub appearance: TextFieldAppearance,
    pub lines: TextFieldLines,
    pub kind: TextFieldKind,
    pub editability: TextFieldEditability,
    pub placeholder: Option<&'a str>,
    pub supporting_text: Option<&'a str>,
    pub error: Option<&'a str>,
    pub required: bool,
    pub autocomplete: Option<&'a str>,
    pub autofocus: bool,
    pub label_above: bool,
    pub adornments: TextFieldAdornments<'a>,
    pub counter: Option<TextFieldCounterOptions<'a>>,
    pub on_input: Option<H::Handler>,
    pub on_change: Option<H::Handler>,
    pub density: Option<Density>,
    pub data_attrs: Vec<(Cow<'static, str>, Cow<'static, str>)>,
    /// A `disabled` that follows a value of the host. It wins over the fixed one.
    pub live_disabled: Option<Live<bool>>,
    /// A `value` that follows a value of the host. It wins over the fixed one.
    /// The value of a password field never gets into the HTML.
    pub live_value: Option<Live<String>>,
    /// An `error` that follows a value of the host. It wins over the fixed one.
    /// With an `over_limit_error`, set [`Self::live_value`] too.
    pub live_error: Option<Live<Option<String>>>,
    /// A `supporting_text` that follows a value of the host. It wins over the fixed one.
    pub live_supporting_text: Option<Live<Option<String>>>,
}

impl<'a, H: Host> TextFieldOptions<'a, H> {
    pub fn new(id: &'a str, name: &'a str, label: &'a str) -> Self {
        Self {
            id,
            name,
            label,
            value: "",
            appearance: TextFieldAppearance::Outlined,
            lines: TextFieldLines::SingleLine,
            kind: TextFieldKind::Text,
            editability: TextFieldEditability::Editable,
            placeholder: None,
            supporting_text: None,
            error: None,
            required: false,
            autocomplete: None,
            autofocus: false,
            label_above: false,
            adornments: TextFieldAdornments::default(),
            counter: None,
            on_input: None,
            on_change: None,
            density: None,
            data_attrs: Vec::new(),
            live_disabled: None,
            live_value: None,
            live_error: None,
            live_supporting_text: None,
        }
    }

    pub fn value(mut self, value: &'a str) -> Self {
        self.value = value;
        self
    }

    pub fn appearance(mut self, appearance: TextFieldAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    pub fn lines(mut self, lines: TextFieldLines) -> Self {
        self.lines = lines;
        self
    }

    pub fn kind(mut self, kind: TextFieldKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn editability(mut self, editability: TextFieldEditability) -> Self {
        self.editability = editability;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        if disabled {
            self.editability = TextFieldEditability::Disabled;
        } else if self.editability == TextFieldEditability::Disabled {
            self.editability = TextFieldEditability::Editable;
        }
        self
    }

    pub fn readonly(mut self, readonly: bool) -> Self {
        if readonly {
            self.editability = TextFieldEditability::ReadOnly;
        } else if self.editability == TextFieldEditability::ReadOnly {
            self.editability = TextFieldEditability::Editable;
        }
        self
    }

    pub fn placeholder(mut self, placeholder: &'a str) -> Self {
        self.placeholder = Some(placeholder);
        self
    }

    pub fn supporting_text(mut self, supporting_text: &'a str) -> Self {
        self.supporting_text = Some(supporting_text);
        self
    }

    pub fn error(mut self, error: &'a str) -> Self {
        self.error = Some(error);
        self
    }

    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    pub fn autocomplete(mut self, autocomplete: &'a str) -> Self {
        self.autocomplete = Some(autocomplete);
        self
    }

    pub fn autofocus(mut self, autofocus: bool) -> Self {
        self.autofocus = autofocus;
        self
    }

    pub fn label_above(mut self, label_above: bool) -> Self {
        self.label_above = label_above;
        self
    }

    pub fn leading_icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.adornments.leading_icon = Some(icon.into());
        self
    }

    pub fn trailing_icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.adornments.trailing_icon = Some(icon.into());
        self
    }

    pub fn prefix(mut self, visual: &'a str, spoken_name: &'a str) -> Self {
        self.adornments.prefix = Some(TextFieldAffix::new(visual, spoken_name));
        self
    }

    pub fn suffix(mut self, visual: &'a str, spoken_name: &'a str) -> Self {
        self.adornments.suffix = Some(TextFieldAffix::new(visual, spoken_name));
        self
    }

    pub fn counter(mut self, max_graphemes: usize) -> Self {
        self.counter = Some(TextFieldCounterOptions::new(max_graphemes));
        self
    }

    pub fn counter_options(mut self, counter: TextFieldCounterOptions<'a>) -> Self {
        self.counter = Some(counter);
        self
    }

    pub fn on_input(mut self, handler: H::Handler) -> Self {
        self.on_input = Some(handler);
        self
    }

    pub fn on_change(mut self, handler: H::Handler) -> Self {
        self.on_change = Some(handler);
        self
    }

    /// A `disabled` that follows a value of the host. It wins over the fixed one.
    pub fn live_disabled(mut self, disabled: Live<bool>) -> Self {
        self.live_disabled = Some(disabled);
        self
    }

    /// A `value` that follows a value of the host. It wins over the fixed one.
    /// The value of a password field never gets into the HTML.
    pub fn live_value(mut self, value: Live<String>) -> Self {
        self.live_value = Some(value);
        self
    }

    /// An `error` that follows a value of the host. It wins over the fixed one.
    /// With an `over_limit_error`, set [`Self::live_value`] too.
    pub fn live_error(mut self, error: Live<Option<String>>) -> Self {
        self.live_error = Some(error);
        self
    }

    /// A `supporting_text` that follows a value of the host. It wins over the fixed one.
    pub fn live_supporting_text(mut self, supporting_text: Live<Option<String>>) -> Self {
        self.live_supporting_text = Some(supporting_text);
        self
    }

    pub fn density(mut self, density: Density) -> Self {
        self.density = Some(density);
        self
    }

    pub fn data(
        mut self,
        name: impl Into<Cow<'static, str>>,
        value: impl Into<Cow<'static, str>>,
    ) -> Self {
        self.data_attrs.push((name.into(), value.into()));
        self
    }
}

/// Build a Material 3 HTML text field wrapped in `<surface-text-field class="sm-text-field-host">`.
///
/// Returns `None` for a blank or whitespace-containing `id`, a blank `name` or
/// `label`, `TextFieldLines::Multiline(0)`, `counter.max_graphemes == 0`, or
/// invalid `data-*` attributes.
pub fn text_field<H: Host>(options: TextFieldOptions<'_, H>) -> Option<Node<H>> {
    if !is_valid_id(options.id) || options.name.trim().is_empty() || options.label.trim().is_empty()
    {
        return None;
    }
    if matches!(options.lines, TextFieldLines::Multiline(0)) {
        return None;
    }
    if let Some(counter) = options.counter {
        if counter.max_graphemes == 0 {
            return None;
        }
    }

    let live_disabled = options.live_disabled.as_ref();
    let fixed_disabled = options.editability == TextFieldEditability::Disabled;
    let disabled = first(live_disabled, fixed_disabled);
    let readonly = options.editability == TextFieldEditability::ReadOnly;
    let is_password =
        options.lines == TextFieldLines::SingleLine && options.kind == TextFieldKind::Password;

    // Never echo password values into rendered HTML.
    let live_value = options.live_value.as_ref().filter(|_| !is_password);
    let rendered_value: Cow<'_, str> = match live_value {
        Some(live) => Cow::Owned(live.get()),
        None if is_password => Cow::Borrowed(""),
        None => Cow::Borrowed(options.value),
    };

    let counter_state = options.counter.map(|counter| {
        let count = rendered_value.graphemes(true).count();
        let exceeded = !disabled && count > counter.max_graphemes;
        (counter, count, exceeded)
    });

    let over_limit = options.counter.and_then(|counter| {
        let message = counter.over_limit_error?;
        (!message.trim().is_empty()).then_some((counter.max_graphemes, message))
    });
    let live_error = match over_limit {
        Some((max, message)) if live_value.is_some() || options.live_error.is_some() => {
            Some(live_field_error(
                (options.error, options.live_error.as_ref()),
                (&rendered_value, live_value),
                (max, message),
            ))
        }
        _ => options.live_error.clone(),
    };
    // Also while the field is disabled: it can become enabled later.
    let error = options.error.filter(|s| !s.trim().is_empty()).or_else(|| {
        let (counter, count, _) = counter_state?;
        let (_, message) = over_limit?;
        (count > counter.max_graphemes).then_some(message)
    });
    // Disabled fields show no error and are never invalid.
    let support = SupportOptions {
        disabled: fixed_disabled,
        live_disabled,
        error: error.map(Cow::Borrowed),
        live_error: live_error.as_ref(),
        supporting_text: options.supporting_text,
        live_supporting_text: options.live_supporting_text.as_ref(),
    }
    .resolve();
    let has_error = support.has_error;

    let support_id = support
        .has_line()
        .then(|| format!("{}-support", options.id));
    let prefix_id = options
        .adornments
        .prefix
        .as_ref()
        .filter(|a| !a.visual.is_empty())
        .map(|_| format!("{}-prefix", options.id));
    let suffix_id = options
        .adornments
        .suffix
        .as_ref()
        .filter(|a| !a.visual.is_empty())
        .map(|_| format!("{}-suffix", options.id));
    let count_id = counter_state.map(|_| format!("{}-count", options.id));

    // Order per docs/material-web/text-field.md: support, prefix, suffix, count.
    let mut described_by = Vec::new();
    if let Some(id) = &support_id {
        described_by.push(id.as_str());
    }
    if let Some(id) = &prefix_id {
        described_by.push(id.as_str());
    }
    if let Some(id) = &suffix_id {
        described_by.push(id.as_str());
    }
    if let Some(id) = &count_id {
        described_by.push(id.as_str());
    }

    let placeholder = options.placeholder.filter(|p| !p.is_empty()).unwrap_or(" ");

    let mut root_classes = vec!["sm-text-field", options.appearance.class_name()];
    if has_error {
        root_classes.push("sm-text-field--error");
    }
    if options.label_above {
        root_classes.push("sm-text-field--label-above");
    }
    if options.lines == TextFieldLines::Grow {
        root_classes.push("sm-text-field--grow");
    }
    if disabled {
        root_classes.push("sm-text-field--disabled");
    }
    if counter_state.is_some_and(|(_, _, exceeded)| exceeded) {
        root_classes.push("sm-text-field--over-limit");
    }

    // The text and the classes of the counter belong to the script: it knows what
    // the user typed. It follows the host with issue 577.
    let mut root_bindings = Bindings::new();
    root_bindings.class("sm-text-field--error", support.live_error.as_ref());
    root_bindings.class("sm-text-field--disabled", live_disabled);

    let mut control_bindings = Bindings::new();
    control_bindings.value(options.live_value.as_ref());
    control_bindings.flag("disabled", live_disabled);
    control_bindings.flag("aria-invalid", support.live_error.as_ref());

    let mut control = match options.lines {
        TextFieldLines::SingleLine => {
            let mut input = Element::new("input");
            input.push_attr("id", options.id.to_owned());
            input.push_attr("class", "sm-text-field__input");
            input.push_attr("type", options.kind.input_type());
            input.push_attr("name", options.name.to_owned());
            input.push_attr("value", rendered_value.into_owned());
            input.push_attr("placeholder", placeholder.to_owned());
            input
        }
        TextFieldLines::Multiline(rows) => {
            let mut textarea = Element::new("textarea");
            textarea.push_attr("id", options.id.to_owned());
            textarea.push_attr("class", "sm-text-field__input");
            textarea.push_attr("name", options.name.to_owned());
            textarea.push_attr("rows", rows.to_string());
            textarea.push_attr("placeholder", placeholder.to_owned());
            if !rendered_value.is_empty() {
                textarea.push_child(Node::text(rendered_value.into_owned()));
            }
            textarea
        }
        TextFieldLines::Grow => {
            let mut textarea = Element::new("textarea");
            textarea.push_attr("id", options.id.to_owned());
            textarea.push_attr("class", "sm-text-field__input");
            textarea.push_attr("name", options.name.to_owned());
            textarea.push_attr("rows", "1");
            textarea.push_attr("placeholder", placeholder.to_owned());
            if !rendered_value.is_empty() {
                textarea.push_child(Node::text(rendered_value.into_owned()));
            }
            textarea
        }
    };

    if let Some(ac) = options.autocomplete.filter(|s| !s.is_empty()) {
        control.push_attr("autocomplete", ac.to_owned());
    }
    // `required` has no effect on readonly inputs per HTML standard.
    if options.required && !readonly {
        control.push_flag("required", true);
    }
    if readonly {
        control.push_flag("readonly", true);
    }
    if disabled {
        control.push_flag("disabled", true);
    }
    if options.autofocus && !disabled {
        control.push_flag("autofocus", true);
    }
    if has_error {
        control.push_flag("aria-invalid", true);
    }
    if !described_by.is_empty() {
        control.push_attr("aria-describedby", described_by.join(" "));
    }
    if let Some(handler) = options.on_input {
        control.push_event(Event::Input, handler);
    }
    if let Some(handler) = options.on_change {
        control.push_event(Event::Change, handler);
    }

    let mut face = Element::new("div").attr("class", "sm-text-field__face");

    if let Some(icon) = options.adornments.leading_icon {
        face.push_child(
            Element::new("span")
                .attr("class", "sm-text-field__icon sm-text-field__icon--leading")
                .child(icon_node(&icon, None))
                .into_node(),
        );
    }

    if let (Some(prefix), Some(id)) = (options.adornments.prefix, prefix_id) {
        face.push_child(affix_node("sm-text-field__prefix", id, prefix));
    }

    face.push_child(control_bindings.bind(control));

    face.push_child(
        Element::new("label")
            .attr("class", "sm-text-field__label")
            .attr("for", options.id.to_owned())
            .text(options.label.to_owned())
            .into_node(),
    );

    if let (Some(suffix), Some(id)) = (options.adornments.suffix, suffix_id) {
        face.push_child(affix_node("sm-text-field__suffix", id, suffix));
    }

    if let Some(icon) = options.adornments.trailing_icon {
        face.push_child(
            Element::new("span")
                .attr("class", "sm-text-field__icon sm-text-field__icon--trailing")
                .child(icon_node(&icon, None))
                .into_node(),
        );
    }

    if options.appearance == TextFieldAppearance::Outlined {
        face.push_child(
            Element::new("span")
                .attr("class", "sm-text-field__outline")
                .flag("aria-hidden", true)
                .child(
                    Element::new("span")
                        .attr("class", "sm-text-field__notch")
                        .text(options.label.to_owned())
                        .into_node(),
                )
                .into_node(),
        );
    }

    let mut root = Element::new("div").attr("class", root_classes.join(" "));
    root.push_density(options.density);
    root.push_data_attrs(options.data_attrs)?;
    root.push_child(face.into_node());

    if support.has_line() || counter_state.is_some() {
        let mut below = Element::new("div").attr("class", "sm-text-field__below");
        if let Some(id) = support_id {
            below.push_child(support.line(id, "sm-text-field__support"));
        }
        if let (Some((counter, count, exceeded)), Some(id)) = (counter_state, count_id) {
            let class = if exceeded {
                "sm-text-field__count sm-text-field__count--error"
            } else {
                "sm-text-field__count"
            };
            below.push_child(
                Element::new("p")
                    .attr("id", id)
                    .attr("class", class)
                    .attr("data-sm-counter", counter.max_graphemes.to_string())
                    .text(format!("{count}/{}", counter.max_graphemes))
                    .into_node(),
            );
        }
        // The counter is always there. Without it an empty row takes no space.
        root.push_child(if counter_state.is_some() {
            below.into_node()
        } else {
            support.hide(below)
        });
    }

    Some(
        Element::new("surface-text-field")
            .attr("class", "sm-text-field-host")
            .child(root_bindings.bind(root))
            .into_node(),
    )
}

/// The error of a field, or else the message of its counter.
fn live_field_error(
    (error, live_error): (Option<&str>, Option<&Live<Option<String>>>),
    (value, live_value): (&str, Option<&Live<String>>),
    (max, message): (usize, &str),
) -> Live<Option<String>> {
    let (error, live_error) = (error.map(str::to_owned), live_error.cloned());
    let (value, live_value) = (value.to_owned(), live_value.cloned());
    let message = message.to_owned();
    Live::new(move || {
        let own = first(live_error.as_ref(), error.clone()).filter(|s| !s.trim().is_empty());
        own.or_else(|| {
            let value = first(live_value.as_ref(), value.clone());
            (value.graphemes(true).count() > max).then(|| message.clone())
        })
    })
}

fn affix_node<H: Host>(class: &'static str, id: String, affix: TextFieldAffix<'_>) -> Node<H> {
    let mut span = Element::new("span").attr("id", id).attr("class", class);
    span.push_child(
        Element::new("span")
            .flag("aria-hidden", true)
            .text(affix.visual.to_owned())
            .into_node(),
    );
    let spoken = if affix.spoken_name.trim().is_empty() {
        affix.visual
    } else {
        affix.spoken_name
    };
    span.push_child(
        Element::new("span")
            .attr("class", "sm-visually-hidden")
            .text(spoken.to_owned())
            .into_node(),
    );
    span.into_node()
}
