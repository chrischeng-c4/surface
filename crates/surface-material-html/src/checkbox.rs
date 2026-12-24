//! Material 3 HTML checkbox component (`<surface-checkbox>`).

use std::borrow::Cow;

use surface_material_tokens::{Density, MaterialSymbol};

use crate::host::Host;
use crate::icon::{icon_node, IconSource};
use crate::live::{first, Bindings, Live, SupportOptions};
use crate::node::{is_valid_id, Element, Event, Node};

/// Selection state of a Material 3 checkbox.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CheckboxState {
    #[default]
    Unchecked,
    Checked,
    Indeterminate,
}

/// Options for a Material 3 HTML checkbox.
#[non_exhaustive]
pub struct CheckboxOptions<'a, H: Host> {
    pub id: &'a str,
    pub name: &'a str,
    pub label: &'a str,
    pub value: &'a str,
    pub state: CheckboxState,
    pub disabled: bool,
    pub required: bool,
    pub supporting_text: Option<&'a str>,
    pub error: Option<&'a str>,
    pub on_change: Option<H::Handler>,
    pub density: Option<Density>,
    pub data_attrs: Vec<(Cow<'static, str>, Cow<'static, str>)>,
    /// A checked state that follows a value of the host. It wins over `state`.
    pub live_checked: Option<Live<bool>>,
    /// A `disabled` that follows a value of the host. It wins over the fixed one.
    pub live_disabled: Option<Live<bool>>,
}

impl<'a, H: Host> CheckboxOptions<'a, H> {
    pub fn new(id: &'a str, name: &'a str, label: &'a str) -> Self {
        Self {
            id,
            name,
            label,
            value: "on",
            state: CheckboxState::Unchecked,
            disabled: false,
            required: false,
            supporting_text: None,
            error: None,
            on_change: None,
            density: None,
            data_attrs: Vec::new(),
            live_checked: None,
            live_disabled: None,
        }
    }

    pub fn value(mut self, value: &'a str) -> Self {
        self.value = value;
        self
    }

    pub fn state(mut self, state: CheckboxState) -> Self {
        self.state = state;
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.state = if checked {
            CheckboxState::Checked
        } else {
            CheckboxState::Unchecked
        };
        self
    }

    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        if indeterminate {
            self.state = CheckboxState::Indeterminate;
        } else if self.state == CheckboxState::Indeterminate {
            self.state = CheckboxState::Unchecked;
        }
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    pub fn supporting_text(mut self, text: &'a str) -> Self {
        self.supporting_text = Some(text);
        self
    }

    pub fn error(mut self, error: &'a str) -> Self {
        self.error = Some(error);
        self
    }

    pub fn on_change(mut self, handler: H::Handler) -> Self {
        self.on_change = Some(handler);
        self
    }

    /// A checked state that follows a value of the host. It wins over `state`.
    pub fn live_checked(mut self, checked: Live<bool>) -> Self {
        self.live_checked = Some(checked);
        self
    }

    /// A `disabled` that follows a value of the host. It wins over the fixed one.
    pub fn live_disabled(mut self, disabled: Live<bool>) -> Self {
        self.live_disabled = Some(disabled);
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

/// Build a Material 3 HTML checkbox wrapped in `<surface-checkbox class="sm-checkbox-host">`.
///
/// Returns `None` for a blank or whitespace-containing `id`, a blank `name` or
/// `label`, or invalid `data-*` attributes.
pub fn checkbox<H: Host>(options: CheckboxOptions<'_, H>) -> Option<Node<H>> {
    if !is_valid_id(options.id) || options.name.trim().is_empty() || options.label.trim().is_empty()
    {
        return None;
    }

    let live_checked = options.live_checked.as_ref();
    let live_disabled = options.live_disabled.as_ref();
    let is_checked = first(live_checked, options.state == CheckboxState::Checked);
    let is_indeterminate = live_checked.is_none() && options.state == CheckboxState::Indeterminate;
    let disabled = first(live_disabled, options.disabled);

    let support = SupportOptions {
        disabled: options.disabled,
        live_disabled,
        error: options.error.map(Cow::Borrowed),
        live_error: None,
        supporting_text: options.supporting_text,
        live_supporting_text: None,
    }
    .resolve();
    let has_error = support.has_error;
    let support_id = support
        .has_line()
        .then(|| format!("{}-support", options.id));

    let mut root_classes = vec!["sm-checkbox"];
    if is_indeterminate {
        root_classes.push("sm-checkbox--indeterminate");
    }
    if has_error {
        root_classes.push("sm-checkbox--error");
    }
    if disabled {
        root_classes.push("sm-checkbox--disabled");
    }

    let mut root_bindings = Bindings::new();
    root_bindings.class("sm-checkbox--error", support.live_error.as_ref());
    root_bindings.class("sm-checkbox--disabled", live_disabled);

    let mut input_bindings = Bindings::new();
    input_bindings.checked(live_checked);
    input_bindings.flag("disabled", live_disabled);
    input_bindings.flag("aria-invalid", support.live_error.as_ref());

    let mut input = Element::new("input");
    input.push_attr("id", options.id.to_owned());
    input.push_attr("class", "sm-checkbox__input");
    input.push_attr("type", "checkbox");
    input.push_attr("name", options.name.to_owned());
    input.push_attr("value", options.value.to_owned());

    if is_checked {
        input.push_flag("checked", true);
    }
    if is_indeterminate {
        input.push_attr("aria-checked", "mixed");
        input.push_flag("data-sm-indeterminate", true);
    }
    if options.required {
        input.push_flag("required", true);
    }
    if disabled {
        input.push_flag("disabled", true);
    }
    if has_error {
        input.push_flag("aria-invalid", true);
    }
    if let Some(ref id) = support_id {
        input.push_attr("aria-describedby", id.clone());
    }
    if let Some(handler) = options.on_change {
        input.push_event(Event::Change, handler);
    }

    let box_el = Element::new("span")
        .attr("class", "sm-checkbox__box")
        .flag("aria-hidden", true)
        .child(icon_node(
            &IconSource::Symbol(MaterialSymbol::Check),
            Some("sm-checkbox__icon sm-checkbox__icon--check"),
        ))
        .child(icon_node(
            &IconSource::Symbol(MaterialSymbol::Remove),
            Some("sm-checkbox__icon sm-checkbox__icon--indeterminate"),
        ));

    let control = Element::new("span")
        .attr("class", "sm-checkbox__control")
        .child(input_bindings.bind(input))
        .child(box_el.into_node());

    let label = Element::new("label")
        .attr("class", "sm-checkbox__label")
        .attr("for", options.id.to_owned())
        .text(options.label.to_owned());

    let row = Element::new("div")
        .attr("class", "sm-checkbox__row")
        .child(control.into_node())
        .child(label.into_node());

    let mut root = Element::new("div").attr("class", root_classes.join(" "));
    root.push_density(options.density);
    root.push_data_attrs(options.data_attrs)?;
    root.push_child(row.into_node());

    if let Some(id) = support_id {
        root.push_child(support.line(id, "sm-checkbox__support"));
    }

    Some(
        Element::new("surface-checkbox")
            .attr("class", "sm-checkbox-host")
            .child(root_bindings.bind(root))
            .into_node(),
    )
}
