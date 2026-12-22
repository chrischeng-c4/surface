//! Material 3 HTML Time Picker component (Input, Dial, and Scroll modes)
//! (`<surface-time-picker>`).

use std::borrow::Cow;

use surface_material_tokens::Density;

use crate::host::Host;
use crate::node::{is_valid_id, Element, Event, Node};

/// Interaction layout mode of a Material 3 time picker.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TimePickerMode {
    #[default]
    Input,
    Dial,
    Scroll,
}

impl TimePickerMode {
    fn class_name(self) -> &'static str {
        match self {
            Self::Input => "sm-time-picker--input",
            Self::Dial => "sm-time-picker--dial",
            Self::Scroll => "sm-time-picker--scroll",
        }
    }

    fn data_value(self) -> &'static str {
        match self {
            Self::Input => "input",
            Self::Dial => "dial",
            Self::Scroll => "scroll",
        }
    }
}

/// 24-hour or 12-hour (AM/PM) clock display format.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TimeClockFormat {
    #[default]
    Hour24,
    Hour12,
}

impl TimeClockFormat {
    fn data_value(self) -> &'static str {
        match self {
            Self::Hour24 => "24h",
            Self::Hour12 => "12h",
        }
    }
}

/// Options for a Material 3 HTML Time Picker (`<surface-time-picker>`).
#[non_exhaustive]
pub struct TimePickerOptions<'a, H: Host> {
    pub id: &'a str,
    pub name: &'a str,
    pub label: &'a str,
    pub mode: TimePickerMode,
    pub format: TimeClockFormat,
    /// Valid hour in `0..=23`.
    pub hour: Option<u8>,
    /// Valid minute in `0..=59`.
    pub minute: Option<u8>,
    pub open: bool,
    pub supporting_text: Option<&'a str>,
    pub error: Option<&'a str>,
    pub disabled: bool,
    pub required: bool,
    pub density: Option<Density>,
    pub on_change: Option<H::Handler>,
    pub data_attrs: Vec<(Cow<'static, str>, Cow<'static, str>)>,
}

impl<'a, H: Host> TimePickerOptions<'a, H> {
    pub fn new(id: &'a str, name: &'a str, label: &'a str) -> Self {
        Self {
            id,
            name,
            label,
            mode: TimePickerMode::Input,
            format: TimeClockFormat::Hour24,
            hour: None,
            minute: None,
            open: false,
            supporting_text: None,
            error: None,
            disabled: false,
            required: false,
            density: None,
            on_change: None,
            data_attrs: Vec::new(),
        }
    }

    pub fn mode(mut self, mode: TimePickerMode) -> Self {
        self.mode = mode;
        self
    }

    pub fn format(mut self, format: TimeClockFormat) -> Self {
        self.format = format;
        self
    }

    pub fn time(mut self, hour: u8, minute: u8) -> Self {
        self.hour = Some(hour);
        self.minute = Some(minute);
        self
    }

    pub fn hour(mut self, hour: u8) -> Self {
        self.hour = Some(hour);
        self
    }

    pub fn minute(mut self, minute: u8) -> Self {
        self.minute = Some(minute);
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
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

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    pub fn density(mut self, density: Density) -> Self {
        self.density = Some(density);
        self
    }

    pub fn on_change(mut self, handler: H::Handler) -> Self {
        self.on_change = Some(handler);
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

/// Build a Material 3 HTML Time Picker wrapped in `<surface-time-picker class="sm-time-picker-host">`.
///
/// Emits a zero-JS progressive `<input type="time">` fallback paired with
/// interactive hour/minute spinbuttons, optional AM/PM period selector, and
/// mode-specific Dial or Scroll controls (strictly CSP-safe, zero inline styles).
///
/// Returns `None` for an invalid `id`, blank `name` or `label`, `hour > 23`,
/// `minute > 59`, or invalid `data-*` attributes.
pub fn time_picker<H: Host>(options: TimePickerOptions<'_, H>) -> Option<Node<H>> {
    if !is_valid_id(options.id) || options.name.trim().is_empty() || options.label.trim().is_empty()
    {
        return None;
    }
    if options.hour.is_some_and(|h| h > 23) || options.minute.is_some_and(|m| m > 59) {
        return None;
    }

    let hour24 = options.hour.unwrap_or(9);
    let minute = options.minute.unwrap_or(0);
    let is_pm = hour24 >= 12;
    let display_hour = match options.format {
        TimeClockFormat::Hour24 => hour24,
        TimeClockFormat::Hour12 => match hour24 % 12 {
            0 => 12,
            h => h,
        },
    };
    let (min_hour, max_hour) = match options.format {
        TimeClockFormat::Hour24 => (0u8, 23u8),
        TimeClockFormat::Hour12 => (1u8, 12u8),
    };

    let active_error = if options.disabled {
        None
    } else {
        options.error.filter(|s| !s.trim().is_empty())
    };
    let has_error = active_error.is_some();
    let support_text = active_error.or_else(|| options.supporting_text.filter(|s| !s.is_empty()));
    let support_id = support_text.map(|_| format!("{}-support", options.id));
    let native_id = format!("{}-native", options.id);
    let hour_id = format!("{}-hour", options.id);
    let minute_id = format!("{}-minute", options.id);

    let mut classes = vec!["sm-time-picker", options.mode.class_name()];
    if options.open {
        classes.push("sm-time-picker--open");
    }
    if has_error {
        classes.push("sm-time-picker--error");
    }
    if options.disabled {
        classes.push("sm-time-picker--disabled");
    }

    let mut native_input = Element::new("input")
        .attr("id", native_id.clone())
        .attr("class", "sm-time-picker__native")
        .attr("type", "time")
        .attr("name", options.name.to_owned())
        .flag("data-sm-time-native", true);
    if options.hour.is_some() || options.minute.is_some() {
        native_input.push_attr("value", format!("{hour24:02}:{minute:02}"));
    }
    if options.required {
        native_input.push_flag("required", true);
    }
    if options.disabled {
        native_input.push_flag("disabled", true);
    }
    if has_error {
        native_input.push_flag("aria-invalid", true);
    }
    if let Some(ref sid) = support_id {
        native_input.push_attr("aria-describedby", sid.clone());
    }
    if let Some(handler) = options.on_change {
        native_input.push_event(Event::Change, handler);
    }

    // With no value the fields say so: the script hides the native input.
    let has_value = options.hour.is_some() || options.minute.is_some();
    let mut hour_input = Element::new("input")
        .attr("id", hour_id.clone())
        .attr("class", "sm-time-picker__segment sm-time-picker__hour")
        .attr("type", "text")
        .attr("inputmode", "numeric")
        .attr("role", "spinbutton")
        .attr("aria-label", format!("{} hour", options.label))
        .attr("aria-valuemin", min_hour.to_string())
        .attr("aria-valuemax", max_hour.to_string())
        .attr("placeholder", "--")
        .attr("maxlength", "2")
        .flag("data-sm-time-hour", true);
    let mut minute_input = Element::new("input")
        .attr("id", minute_id.clone())
        .attr("class", "sm-time-picker__segment sm-time-picker__minute")
        .attr("type", "text")
        .attr("inputmode", "numeric")
        .attr("role", "spinbutton")
        .attr("aria-label", format!("{} minute", options.label))
        .attr("aria-valuemin", "0")
        .attr("aria-valuemax", "59")
        .attr("placeholder", "--")
        .attr("maxlength", "2")
        .flag("data-sm-time-minute", true);

    for (field, value) in [(&mut hour_input, display_hour), (&mut minute_input, minute)] {
        if has_value {
            field.push_attr("aria-valuenow", value.to_string());
            field.push_attr("value", format!("{value:02}"));
        }
        if has_error {
            field.push_flag("aria-invalid", true);
        }
        if let Some(ref sid) = support_id {
            field.push_attr("aria-describedby", sid.clone());
        }
        if options.disabled {
            field.push_flag("disabled", true);
        }
    }
    if options.required {
        hour_input.push_flag("aria-required", true);
    }

    let mut segments = Element::new("div")
        .attr("class", "sm-time-picker__segments")
        .attr("role", "group")
        .attr("aria-label", options.label.to_owned())
        .child(
            Element::new("div")
                .attr("class", "sm-time-picker__field")
                .child(hour_input.into_node())
                .child(
                    Element::new("label")
                        .attr("class", "sm-time-picker__unit")
                        .attr("for", hour_id)
                        .text("Hour")
                        .into_node(),
                )
                .into_node(),
        )
        .child(
            Element::new("span")
                .attr("class", "sm-time-picker__colon")
                .flag("aria-hidden", true)
                .text(":")
                .into_node(),
        )
        .child(
            Element::new("div")
                .attr("class", "sm-time-picker__field")
                .child(minute_input.into_node())
                .child(
                    Element::new("label")
                        .attr("class", "sm-time-picker__unit")
                        .attr("for", minute_id)
                        .text("Minute")
                        .into_node(),
                )
                .into_node(),
        );

    if options.format == TimeClockFormat::Hour12 {
        let mut am_btn = Element::new("button")
            .attr("type", "button")
            .attr(
                "class",
                if !is_pm {
                    "sm-time-picker__period-btn sm-time-picker__period-btn--active"
                } else {
                    "sm-time-picker__period-btn"
                },
            )
            .flag("aria-pressed", !is_pm)
            .attr("data-sm-time-period", "am")
            .text("AM");
        let mut pm_btn = Element::new("button")
            .attr("type", "button")
            .attr(
                "class",
                if is_pm {
                    "sm-time-picker__period-btn sm-time-picker__period-btn--active"
                } else {
                    "sm-time-picker__period-btn"
                },
            )
            .flag("aria-pressed", is_pm)
            .attr("data-sm-time-period", "pm")
            .text("PM");
        if options.disabled {
            am_btn.push_flag("disabled", true);
            pm_btn.push_flag("disabled", true);
        }
        segments.push_child(
            Element::new("div")
                .attr("class", "sm-time-picker__period")
                .attr("role", "group")
                .attr("aria-label", "Period")
                .child(am_btn.into_node())
                .child(pm_btn.into_node())
                .into_node(),
        );
    }

    let mut root = Element::new("div")
        .attr("id", options.id.to_owned())
        .attr("class", classes.join(" "))
        .attr("data-sm-time-mode", options.mode.data_value())
        .attr("data-sm-time-format", options.format.data_value())
        .attr("data-sm-hour", hour24.to_string())
        .attr("data-sm-minute", minute.to_string());
    root.push_density(options.density);
    root.push_data_attrs(options.data_attrs)?;

    root.push_child(
        Element::new("label")
            .attr("class", "sm-time-picker__label")
            .attr("for", native_id)
            .text(options.label.to_owned())
            .into_node(),
    );
    root.push_child(native_input.into_node());
    root.push_child(segments.into_node());

    if options.mode == TimePickerMode::Dial {
        let shown = has_value.then_some(display_hour);
        root.push_child(clock_face(
            options.id,
            options.format,
            shown,
            options.disabled,
        ));
    }

    if options.mode == TimePickerMode::Scroll {
        let mut columns = Element::new("div")
            .attr("class", "sm-time-picker__columns")
            .flag("aria-hidden", true)
            .child(column(
                "hour",
                (min_hour..=max_hour).map(|hour| (hour.to_string(), hour_label(hour))),
                has_value.then(|| display_hour.to_string()),
            ))
            .child(column(
                "minute",
                (0..=59u8).map(|minute| (minute.to_string(), format!("{minute:02}"))),
                has_value.then(|| minute.to_string()),
            ));
        if options.format == TimeClockFormat::Hour12 {
            columns.push_child(column(
                "period",
                [("am", "AM"), ("pm", "PM")]
                    .into_iter()
                    .map(|(value, label)| (value.to_owned(), label.to_owned())),
                Some(if is_pm { "pm" } else { "am" }.to_owned()),
            ));
        }
        root.push_child(columns.into_node());
    }

    if let (Some(text), Some(sid)) = (support_text, support_id) {
        root.push_child(
            Element::new("p")
                .attr("id", sid)
                .attr("class", "sm-time-picker__support")
                .text(text.to_owned())
                .into_node(),
        );
    }

    Some(
        Element::new("surface-time-picker")
            .attr("class", "sm-time-picker-host")
            .child(root.into_node())
            .into_node(),
    )
}

/// An hour on the clock face and in a column.
fn hour_label(hour: u8) -> String {
    if hour == 0 {
        "00".to_owned()
    } else {
        hour.to_string()
    }
}

/// A column of the scroll mode, with the parts of a scroll field.
fn column<H: Host>(
    name: &'static str,
    rows: impl Iterator<Item = (String, String)>,
    selected: Option<String>,
) -> Node<H> {
    let mut list = Element::new("ul")
        .attr("class", "sm-scroll-field__wheel sm-time-picker__column")
        .attr("data-sm-time-column", name)
        .attr("tabindex", "-1");
    for (value, label) in rows {
        let class = if selected.as_deref() == Some(value.as_str()) {
            "sm-scroll-field__option sm-scroll-field__option--active"
        } else {
            "sm-scroll-field__option"
        };
        list.push_child(
            Element::new("li")
                .attr("class", class)
                .attr("data-sm-scroll-value", value)
                .text(label)
                .into_node(),
        );
    }
    list.into_node()
}

/// The end of the hand for one of `slots` places on a ring, in percent of the
/// drawing. The drawing is the square around the outer ring.
fn dial_point(slot: u8, slots: u8, radius: f64) -> (String, String) {
    let (sin, cos) = (std::f64::consts::TAU * f64::from(slot) / f64::from(slots)).sin_cos();
    let percent = |value: f64| format!("{value:.2}%");
    (percent(50.0 + radius * sin), percent(50.0 - radius * cos))
}

/// The clock face: one slider, with the numbers and the hand as a drawing that
/// a screen reader does not see. The script moves the hand and changes the unit.
fn clock_face<H: Host>(
    id: &str,
    format: TimeClockFormat,
    hour: Option<u8>,
    disabled: bool,
) -> Node<H> {
    const OUTER: f64 = 50.0;
    const INNER: f64 = 32.0;
    let ring = |hour: u8| {
        if format == TimeClockFormat::Hour24 && hour >= 12 {
            INNER
        } else {
            OUTER
        }
    };
    let (first, last, text) = match (format, hour) {
        (TimeClockFormat::Hour24, Some(hour)) => (0, 23, format!("Hour {hour}")),
        (TimeClockFormat::Hour24, None) => (0, 23, "No time".to_owned()),
        (TimeClockFormat::Hour12, Some(hour)) => (1, 12, format!("Hour {hour} of 12")),
        (TimeClockFormat::Hour12, None) => (1, 12, "No time".to_owned()),
    };

    let mut dial = Element::new("div")
        .attr("class", "sm-time-picker__dial")
        .attr("role", "slider")
        .attr("aria-label", "Hour")
        .attr("aria-valuemin", first.to_string())
        .attr("aria-valuemax", last.to_string())
        .attr("aria-valuenow", hour.unwrap_or(first).to_string())
        .attr("aria-valuetext", text)
        .attr("data-sm-dial-unit", "hour");
    if hour.is_none() {
        dial.push_flag("data-sm-dial-empty", true);
    }
    if disabled {
        dial.push_flag("aria-disabled", true);
    } else {
        dial.push_attr("tabindex", "0");
    }

    let numbers = |unit: &'static str, marks: Vec<(String, u8, String, String, String)>| {
        let mut group = Element::new("g")
            .attr("id", format!("{id}-dial-{unit}s"))
            .attr("data-sm-dial-numbers", unit);
        for (class, value, label, x, y) in marks {
            group.push_child(
                Element::new("text")
                    .attr("class", class)
                    .attr("x", x)
                    .attr("y", y)
                    .attr("data-sm-dial-value", value.to_string())
                    .text(label)
                    .into_node(),
            );
        }
        group.into_node()
    };
    let hours = (first..=last)
        .map(|value| {
            let label = hour_label(value);
            let mut class = "sm-time-picker__dial-mark".to_owned();
            if ring(value) == INNER {
                class.push_str(" sm-time-picker__dial-mark--inner");
            }
            if hour == Some(value) {
                class.push_str(" sm-time-picker__dial-mark--active");
            }
            let (x, y) = dial_point(value % 12, 12, ring(value));
            (class, value, label, x, y)
        })
        .collect();
    let minutes = (0..12u8)
        .map(|slot| {
            let (x, y) = dial_point(slot, 12, OUTER);
            let class = "sm-time-picker__dial-mark".to_owned();
            (class, slot * 5, format!("{:02}", slot * 5), x, y)
        })
        .collect();

    let at = hour.unwrap_or(0);
    let (x, y) = dial_point(at % 12, 12, ring(at));
    let circle = |class: &'static str, x: &str, y: &str, radius: &'static str| {
        Element::new("circle")
            .attr("class", class)
            .attr("cx", x.to_owned())
            .attr("cy", y.to_owned())
            .attr("r", radius)
            .into_node()
    };
    // The part of a number under the handle, in the color for that.
    let covered = |unit: &'static str| {
        Element::new("use")
            .attr("class", "sm-time-picker__dial-covered")
            .attr("href", format!("#{id}-dial-{unit}s"))
            .attr("clip-path", format!("url(#{id}-dial-clip)"))
            .attr("data-sm-dial-numbers", unit)
            .into_node()
    };
    let drawing = Element::new("svg")
        .attr("class", "sm-time-picker__dial-face")
        .flag("aria-hidden", true)
        .attr("focusable", "false")
        .child(
            Element::new("line")
                .attr("class", "sm-time-picker__dial-hand")
                .attr("x1", "50%")
                .attr("y1", "50%")
                .attr("x2", x.clone())
                .attr("y2", y.clone())
                .into_node(),
        )
        .child(circle("sm-time-picker__dial-center", "50%", "50%", "4"))
        // A handle that lets the hand through would strike out its number.
        .child(circle("sm-time-picker__dial-base", &x, &y, "24"))
        .child(numbers("hour", hours))
        .child(numbers("minute", minutes))
        .child(circle("sm-time-picker__dial-handle", &x, &y, "24"))
        .child(
            Element::new("clipPath")
                .attr("id", format!("{id}-dial-clip"))
                .child(circle("sm-time-picker__dial-clip", &x, &y, "24"))
                .into_node(),
        )
        .child(covered("hour"))
        .child(covered("minute"));
    dial.push_child(drawing.into_node());
    dial.into_node()
}
