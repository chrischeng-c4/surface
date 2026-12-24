//! Material 3 Outlined and Filled HTML text field components.

use std::borrow::Cow;
use std::fmt;
use std::hash::{Hash, Hasher};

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
///
/// Only a page that makes this value gets the code that counts. The value holds
/// a function pointer for that, so no constant that contains one can be a pattern
/// in `match` or `if let`, for example a constant `Some` of this type. A `None`
/// constant can. Compare with `==`.
#[non_exhaustive]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextFieldCounterOptions<'a> {
    pub max_graphemes: usize,
    pub over_limit_error: Option<&'a str>,
    work: CounterWork,
}

impl<'a> TextFieldCounterOptions<'a> {
    pub const fn new(max_graphemes: usize) -> Self {
        Self {
            max_graphemes,
            over_limit_error: None,
            work: CounterWork(count_field),
        }
    }

    pub const fn over_limit_error(mut self, message: &'a str) -> Self {
        self.over_limit_error = Some(message);
        self
    }
}

impl fmt::Debug for TextFieldCounterOptions<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextFieldCounterOptions")
            .field("max_graphemes", &self.max_graphemes)
            .field("over_limit_error", &self.over_limit_error)
            .finish()
    }
}

/// The work of a counter, [`count_field`] in every value.
///
/// `text_field` calls the counter through this pointer only. A page that never
/// makes a counter names [`count_field`] nowhere, so the linker drops it, and
/// with it the tables of `unicode-segmentation`. A direct call from
/// `text_field` would keep them on every page: the counter is an option at run
/// time.
#[derive(Clone, Copy)]
struct CounterWork(for<'m> fn(CounterInput<'_, 'm>) -> Counted<'m>);

// Every value holds the same function, and the address of a function is not a
// stable identity, so two of these are always equal and hash to nothing.
impl PartialEq for CounterWork {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for CounterWork {}

impl Hash for CounterWork {
    fn hash<H: Hasher>(&self, _: &mut H) {}
}

/// What the counter reads from its field.
struct CounterInput<'a, 'm> {
    max: usize,
    over_limit_error: Option<&'m str>,
    /// The value in the HTML: empty for a password.
    value: &'a str,
    live_value: Option<&'a Live<String>>,
    error: Option<&'a str>,
    live_error: Option<&'a Live<Option<String>>>,
    disabled: bool,
}

/// What the counter adds to its field. It borrows the message only.
struct Counted<'m> {
    /// The class of the field while it is over the limit.
    root_class: Option<&'static str>,
    /// The error from the counter, for a field with no error of its own.
    error: Option<&'m str>,
    /// An error that follows the host, in place of the one of the field.
    live_error: Option<Live<Option<String>>>,
    line_class: &'static str,
    limit: String,
    text: String,
}

fn count_field<'m>(input: CounterInput<'_, 'm>) -> Counted<'m> {
    let count = input.value.graphemes(true).count();
    // A disabled field is never over the limit.
    let exceeded = !input.disabled && count > input.max;
    let message = input.over_limit_error.filter(|s| !s.trim().is_empty());
    let live_error = match message {
        Some(message) if input.live_value.is_some() || input.live_error.is_some() => {
            Some(live_field_error(
                (input.error, input.live_error),
                (input.value, input.live_value),
                (input.max, message),
            ))
        }
        _ => None,
    };
    Counted {
        root_class: exceeded.then_some("sm-text-field--over-limit"),
        // Also while the field is disabled: it can become enabled later.
        error: message.filter(|_| count > input.max),
        live_error,
        line_class: if exceeded {
            "sm-text-field__count sm-text-field__count--error"
        } else {
            "sm-text-field__count"
        },
        limit: input.max.to_string(),
        text: format!("{count}/{}", input.max),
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

    let counted = options.counter.map(|counter| {
        (counter.work.0)(CounterInput {
            max: counter.max_graphemes,
            over_limit_error: counter.over_limit_error,
            value: &rendered_value,
            live_value,
            error: options.error,
            live_error: options.live_error.as_ref(),
            disabled,
        })
    });
    let live_error = counted
        .as_ref()
        .and_then(|counted| counted.live_error.clone())
        .or_else(|| options.live_error.clone());
    let error = options
        .error
        .filter(|s| !s.trim().is_empty())
        .or_else(|| counted.as_ref()?.error);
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

    let support_id = support.has_line().then(|| part_id(options.id, "support"));
    let prefix_id = affix_id(options.adornments.prefix, options.id, "prefix");
    let suffix_id = affix_id(options.adornments.suffix, options.id, "suffix");
    let count_id = counted.as_ref().map(|_| part_id(options.id, "count"));

    // Order per docs/material-web/text-field.md: support, prefix, suffix, count.
    let mut described_by = String::new();
    for id in [&support_id, &prefix_id, &suffix_id, &count_id]
        .into_iter()
        .flatten()
    {
        add_word(&mut described_by, id);
    }

    let placeholder = options.placeholder.filter(|p| !p.is_empty()).unwrap_or(" ");

    let mut root_class = String::from("sm-text-field");
    for class in [
        Some(options.appearance.class_name()),
        has_error.then_some("sm-text-field--error"),
        options.label_above.then_some("sm-text-field--label-above"),
        (options.lines == TextFieldLines::Grow).then_some("sm-text-field--grow"),
        disabled.then_some("sm-text-field--disabled"),
        counted.as_ref().and_then(|counted| counted.root_class),
    ]
    .into_iter()
    .flatten()
    {
        add_word(&mut root_class, class);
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

    // An `<input>` has a `type` and a `value`. A `<textarea>` has `rows`, and
    // its value is its text.
    let rows: Option<Cow<'static, str>> = match options.lines {
        TextFieldLines::SingleLine => None,
        TextFieldLines::Multiline(rows) => Some(rows.to_string().into()),
        TextFieldLines::Grow => Some("1".into()),
    };
    let mut control = new_element(if rows.is_some() { "textarea" } else { "input" });
    push_text(&mut control, "id", options.id.to_owned().into());
    push_text(&mut control, "class", "sm-text-field__input".into());
    if rows.is_none() {
        push_text(&mut control, "type", options.kind.input_type().into());
    }
    push_text(&mut control, "name", options.name.to_owned().into());
    let placeholder: Cow<'static, str> = placeholder.to_owned().into();
    let value = rendered_value.into_owned();
    if let Some(rows) = rows {
        push_text(&mut control, "rows", rows);
        push_text(&mut control, "placeholder", placeholder);
        if !value.is_empty() {
            push_node(&mut control, Node::text(value));
        }
    } else {
        push_text(&mut control, "value", value.into());
        push_text(&mut control, "placeholder", placeholder);
    }

    if let Some(ac) = options.autocomplete.filter(|s| !s.is_empty()) {
        push_text(&mut control, "autocomplete", ac.to_owned().into());
    }
    // `required` has no effect on readonly inputs per HTML standard.
    for (name, on) in [
        ("required", options.required && !readonly),
        ("readonly", readonly),
        ("disabled", disabled),
        ("autofocus", options.autofocus && !disabled),
        ("aria-invalid", has_error),
    ] {
        if on {
            control.push_flag(name, true);
        }
    }
    if !described_by.is_empty() {
        push_text(&mut control, "aria-describedby", described_by.into());
    }
    for (event, handler) in [
        (Event::Input, options.on_input),
        (Event::Change, options.on_change),
    ] {
        if let Some(handler) = handler {
            control.push_event(event, handler);
        }
    }

    let mut face = element("div", "sm-text-field__face".into());

    if let Some(icon) = options.adornments.leading_icon {
        let class = "sm-text-field__icon sm-text-field__icon--leading";
        push_node(&mut face, icon_part(class, &icon));
    }

    if let (Some(prefix), Some(id)) = (options.adornments.prefix, prefix_id) {
        push_node(&mut face, affix_node("sm-text-field__prefix", id, prefix));
    }

    push_node(&mut face, control_bindings.bind(control));

    let mut label = element("label", "sm-text-field__label".into());
    push_text(&mut label, "for", options.id.to_owned().into());
    push_node(&mut label, Node::text(options.label.to_owned()));
    push_element(&mut face, label);

    if let (Some(suffix), Some(id)) = (options.adornments.suffix, suffix_id) {
        push_node(&mut face, affix_node("sm-text-field__suffix", id, suffix));
    }

    if let Some(icon) = options.adornments.trailing_icon {
        let class = "sm-text-field__icon sm-text-field__icon--trailing";
        push_node(&mut face, icon_part(class, &icon));
    }

    if options.appearance == TextFieldAppearance::Outlined {
        let mut notch = element("span", "sm-text-field__notch".into());
        push_node(&mut notch, Node::text(options.label.to_owned()));
        let mut outline = element("span", "sm-text-field__outline".into());
        hide_from_readers(&mut outline);
        push_element(&mut outline, notch);
        push_element(&mut face, outline);
    }

    let mut root = element("div", root_class.into());
    root.push_density(options.density);
    root.push_data_attrs(options.data_attrs)?;
    push_element(&mut root, face);

    if support.has_line() || counted.is_some() {
        let mut below = element("div", "sm-text-field__below".into());
        if let Some(id) = support_id {
            push_node(&mut below, support.line(id, "sm-text-field__support"));
        }
        // The counter is always there. Without it an empty row takes no space.
        let below = if let (Some(counted), Some(id)) = (counted, count_id) {
            let mut count = new_element("p");
            push_text(&mut count, "id", id.into());
            push_text(&mut count, "class", counted.line_class.into());
            push_text(&mut count, "data-sm-counter", counted.limit.into());
            push_node(&mut count, Node::text(counted.text));
            push_element(&mut below, count);
            below.into_node()
        } else {
            support.hide(below)
        };
        push_node(&mut root, below);
    }

    let mut host = element("surface-text-field", "sm-text-field-host".into());
    push_node(&mut host, root_bindings.bind(root));
    Some(host.into_node())
}

// `text_field` makes about thirty attributes and children. The helpers below
// are not inlined, so that their code is in the WebAssembly of a page once.

#[inline(never)]
fn push_text<H: Host>(element: &mut Element<H>, name: &'static str, value: Cow<'static, str>) {
    element.push_attr(name, value);
}

#[inline(never)]
fn push_node<H: Host>(element: &mut Element<H>, child: Node<H>) {
    element.push_child(child);
}

#[inline(never)]
fn push_element<H: Host>(parent: &mut Element<H>, child: Element<H>) {
    push_node(parent, child.into_node());
}

#[inline(never)]
fn new_element<H: Host>(tag: &'static str) -> Element<H> {
    Element::new(tag)
}

#[inline(never)]
fn hide_from_readers<H: Host>(element: &mut Element<H>) {
    element.push_flag("aria-hidden", true);
}

/// An element with its class.
#[inline(never)]
fn element<H: Host>(tag: &'static str, class: Cow<'static, str>) -> Element<H> {
    let mut element = new_element(tag);
    push_text(&mut element, "class", class);
    element
}

/// `<id>-<part>`, the ID of a part of the field.
#[inline(never)]
fn part_id(id: &str, part: &str) -> String {
    [id, "-", part].concat()
}

/// The ID of an affix that the field writes.
fn affix_id(affix: Option<TextFieldAffix<'_>>, id: &str, part: &str) -> Option<String> {
    affix
        .filter(|affix| !affix.visual.is_empty())
        .map(|_| part_id(id, part))
}

/// Adds a word to a list that spaces separate.
#[inline(never)]
fn add_word(list: &mut String, word: &str) {
    if !list.is_empty() {
        list.push(' ');
    }
    list.push_str(word);
}

fn icon_part<H: Host>(class: &'static str, icon: &IconSource) -> Node<H> {
    let mut span = element("span", class.into());
    push_node(&mut span, icon_node(icon, None));
    span.into_node()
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
    let mut span = new_element("span");
    push_text(&mut span, "id", id.into());
    push_text(&mut span, "class", class.into());
    let mut visual = new_element("span");
    hide_from_readers(&mut visual);
    push_node(&mut visual, Node::text(affix.visual.to_owned()));
    push_element(&mut span, visual);
    let spoken = if affix.spoken_name.trim().is_empty() {
        affix.visual
    } else {
        affix.spoken_name
    };
    let mut hidden = element("span", "sm-visually-hidden".into());
    push_node(&mut hidden, Node::text(spoken.to_owned()));
    push_element(&mut span, hidden);
    span.into_node()
}
