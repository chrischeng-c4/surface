//! Material 3 HTML Date Picker, Date Range Picker, and Docked Date Picker
//! components (`<surface-date-picker>`).

use std::borrow::Cow;

use surface_material_tokens::{Density, MaterialSymbol};

use crate::host::Host;
use crate::icon::{icon_node, outlined, IconSource};
use crate::node::{is_valid_id, Element, Event, Node};

/// Validated Gregorian calendar date (`year`, `month: 1..=12`, `day: 1..=days_in_month`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CalendarDate {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

impl CalendarDate {
    /// Construct a validated Gregorian calendar date, returning `None` for invalid month/day.
    pub const fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        if month < 1 || month > 12 {
            return None;
        }
        let max_day = days_in_month(year, month);
        if day < 1 || day > max_day {
            return None;
        }
        Some(Self { year, month, day })
    }

    /// Format as ISO-8601 `YYYY-MM-DD` (zero-padded for `<input type="date">`).
    pub fn format_iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// Day of week (`0 = Sunday`, `1 = Monday`, ..., `6 = Saturday`).
    pub const fn weekday(self) -> u8 {
        // Sakamoto's algorithm for Gregorian weekday (0 = Sunday).
        const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
        let y = if self.month < 3 {
            self.year - 1
        } else {
            self.year
        };
        let w = (y + y / 4 - y / 100 + y / 400 + T[(self.month - 1) as usize] + self.day as i32)
            .rem_euclid(7);
        w as u8
    }
}

/// Number of days in a Gregorian `(year, month)` (`month` in `1..=12`).
pub const fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const WEEKDAY_ABBRS: [(&str, &str); 7] = [
    ("S", "Sunday"),
    ("M", "Monday"),
    ("T", "Tuesday"),
    ("W", "Wednesday"),
    ("T", "Thursday"),
    ("F", "Friday"),
    ("S", "Saturday"),
];

// ---------------------------------------------------------------------------
// OK, Cancel and the input mode
// ---------------------------------------------------------------------------

/// The texts of a picker with `confirm`. `None` and a blank text give the
/// English default. The modal and range builders set them one by one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DatePickerTexts<'a> {
    /// The button that writes the dates. `"OK"`.
    pub confirm_label: Option<&'a str>,
    /// The button that closes without them. `"Cancel"`.
    pub cancel_label: Option<&'a str>,
    /// The name of the toggle to the fields. `"Switch to text input"`.
    pub input_mode_label: Option<&'a str>,
    /// The name of the toggle back. `"Switch to calendar"`.
    pub calendar_mode_label: Option<&'a str>,
    /// The title over the fields. `"Enter date"`, or `"Enter dates"` for a
    /// range.
    pub input_title: Option<&'a str>,
    /// `"Enter a date"`.
    pub empty_date_error: Option<&'a str>,
    /// `"Enter a complete date"`.
    pub incomplete_date_error: Option<&'a str>,
    /// `{date}` is `min`. `"Choose a date from {date}."`.
    pub min_date_error: Option<&'a str>,
    /// `{date}` is `max`. `"Choose a date up to {date}."`.
    pub max_date_error: Option<&'a str>,
    /// Range only. `"Choose an end date on or after the start date."`.
    pub end_before_start_error: Option<&'a str>,
}

macro_rules! confirm_methods {
    () => {
        /// OK and Cancel, and an input mode. A day press then marks a draft,
        /// and only OK writes the inputs. Off by default.
        pub fn confirm(mut self, confirm: bool) -> Self {
            self.confirm = confirm;
            self
        }

        /// See [`DatePickerTexts::confirm_label`].
        pub fn confirm_label(mut self, text: &'a str) -> Self {
            self.texts.confirm_label = Some(text);
            self
        }

        /// See [`DatePickerTexts::cancel_label`].
        pub fn cancel_label(mut self, text: &'a str) -> Self {
            self.texts.cancel_label = Some(text);
            self
        }

        /// See [`DatePickerTexts::input_mode_label`].
        pub fn input_mode_label(mut self, text: &'a str) -> Self {
            self.texts.input_mode_label = Some(text);
            self
        }

        /// See [`DatePickerTexts::calendar_mode_label`].
        pub fn calendar_mode_label(mut self, text: &'a str) -> Self {
            self.texts.calendar_mode_label = Some(text);
            self
        }

        /// See [`DatePickerTexts::input_title`].
        pub fn input_title(mut self, text: &'a str) -> Self {
            self.texts.input_title = Some(text);
            self
        }

        /// See [`DatePickerTexts::empty_date_error`].
        pub fn empty_date_error(mut self, text: &'a str) -> Self {
            self.texts.empty_date_error = Some(text);
            self
        }

        /// See [`DatePickerTexts::incomplete_date_error`].
        pub fn incomplete_date_error(mut self, text: &'a str) -> Self {
            self.texts.incomplete_date_error = Some(text);
            self
        }

        /// See [`DatePickerTexts::min_date_error`].
        pub fn min_date_error(mut self, text: &'a str) -> Self {
            self.texts.min_date_error = Some(text);
            self
        }

        /// See [`DatePickerTexts::max_date_error`].
        pub fn max_date_error(mut self, text: &'a str) -> Self {
            self.texts.max_date_error = Some(text);
            self
        }
    };
}

/// One field of the input mode.
struct DraftField {
    id: String,
    label: String,
    part: &'static str,
    value: Option<CalendarDate>,
}

/// What a panel with `confirm` adds.
struct ConfirmParts<'a> {
    texts: DatePickerTexts<'a>,
    /// One field, or the start and the end.
    fields: Vec<DraftField>,
    error_id: String,
}

impl ConfirmParts<'_> {
    /// OK is off until each date is there, allowed and in order.
    fn complete(&self, min: Option<CalendarDate>, max: Option<CalendarDate>) -> bool {
        // A date field of a form and a server take four digits of a year.
        let allowed = |field: &DraftField| {
            field
                .value
                .is_some_and(|date| date.year <= 9999 && !is_out_of_bounds(date, min, max))
        };
        self.fields.iter().all(allowed)
            && self
                .fields
                .windows(2)
                .all(|pair| pair[0].value <= pair[1].value)
    }
}

fn text_or<'a>(text: Option<&'a str>, default: &'a str) -> String {
    text.filter(|text| !text.trim().is_empty())
        .unwrap_or(default)
        .to_owned()
}

// ---------------------------------------------------------------------------
// Modal Date Picker
// ---------------------------------------------------------------------------

/// Options for a Material 3 HTML Modal Date Picker (`<surface-date-picker>`).
#[non_exhaustive]
pub struct DatePickerOptions<'a, H: Host> {
    pub id: &'a str,
    pub name: &'a str,
    pub label: &'a str,
    pub value: Option<CalendarDate>,
    pub min: Option<CalendarDate>,
    pub max: Option<CalendarDate>,
    pub display_month: Option<(i32, u8)>,
    /// The date to mark as today in the server HTML. See [`Self::today`].
    pub today: Option<CalendarDate>,
    pub first_day_of_week: u8,
    pub open: bool,
    pub supporting_text: Option<&'a str>,
    pub error: Option<&'a str>,
    pub disabled: bool,
    pub required: bool,
    pub density: Option<Density>,
    pub on_change: Option<H::Handler>,
    pub data_attrs: Vec<(Cow<'static, str>, Cow<'static, str>)>,
    /// OK, Cancel and the input mode. See [`Self::confirm`].
    pub confirm: bool,
    pub texts: DatePickerTexts<'a>,
}

impl<'a, H: Host> DatePickerOptions<'a, H> {
    confirm_methods!();

    pub fn new(id: &'a str, name: &'a str, label: &'a str) -> Self {
        Self {
            id,
            name,
            label,
            value: None,
            min: None,
            max: None,
            display_month: None,
            today: None,
            first_day_of_week: 0,
            open: false,
            supporting_text: None,
            error: None,
            disabled: false,
            required: false,
            density: None,
            on_change: None,
            data_attrs: Vec::new(),
            confirm: false,
            texts: DatePickerTexts::default(),
        }
    }

    pub fn value(mut self, date: CalendarDate) -> Self {
        self.value = Some(date);
        self
    }

    pub fn min(mut self, date: CalendarDate) -> Self {
        self.min = Some(date);
        self
    }

    pub fn max(mut self, date: CalendarDate) -> Self {
        self.max = Some(date);
        self
    }

    pub fn display_month(mut self, year: i32, month: u8) -> Self {
        self.display_month = Some((year, month));
        self
    }

    /// Today's date in the user's time zone. The server HTML marks it and,
    /// without a value and `display_month`, shows its month, or the nearest
    /// month inside `min` and `max`. The script uses
    /// the date of the browser.
    pub fn today(mut self, date: CalendarDate) -> Self {
        self.today = Some(date);
        self
    }

    pub fn first_day_of_week(mut self, day: u8) -> Self {
        self.first_day_of_week = day;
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

/// Build a Material 3 HTML Modal Date Picker wrapped in `<surface-date-picker>`.
pub fn date_picker<H: Host>(options: DatePickerOptions<'_, H>) -> Option<Node<H>> {
    build_single_date_picker(
        options.id,
        options.name,
        options.label,
        options.value,
        options.min,
        options.max,
        options.display_month,
        options.today,
        options.first_day_of_week,
        options.open,
        options.supporting_text,
        options.error,
        options.disabled,
        options.required,
        options.density,
        options.on_change,
        options.data_attrs,
        true,
        options.confirm.then_some(options.texts),
    )
}

// ---------------------------------------------------------------------------
// Docked Date Picker
// ---------------------------------------------------------------------------

/// Options for a Material 3 HTML Docked Date Picker (`<surface-date-picker>`).
#[non_exhaustive]
pub struct DockedDatePickerOptions<'a, H: Host> {
    pub id: &'a str,
    pub name: &'a str,
    pub label: &'a str,
    pub value: Option<CalendarDate>,
    pub min: Option<CalendarDate>,
    pub max: Option<CalendarDate>,
    pub display_month: Option<(i32, u8)>,
    /// The date to mark as today in the server HTML. See [`Self::today`].
    pub today: Option<CalendarDate>,
    pub first_day_of_week: u8,
    pub open: bool,
    pub supporting_text: Option<&'a str>,
    pub error: Option<&'a str>,
    pub disabled: bool,
    pub required: bool,
    pub density: Option<Density>,
    pub on_change: Option<H::Handler>,
    pub data_attrs: Vec<(Cow<'static, str>, Cow<'static, str>)>,
}

impl<'a, H: Host> DockedDatePickerOptions<'a, H> {
    pub fn new(id: &'a str, name: &'a str, label: &'a str) -> Self {
        Self {
            id,
            name,
            label,
            value: None,
            min: None,
            max: None,
            display_month: None,
            today: None,
            first_day_of_week: 0,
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

    pub fn value(mut self, date: CalendarDate) -> Self {
        self.value = Some(date);
        self
    }

    pub fn min(mut self, date: CalendarDate) -> Self {
        self.min = Some(date);
        self
    }

    pub fn max(mut self, date: CalendarDate) -> Self {
        self.max = Some(date);
        self
    }

    pub fn display_month(mut self, year: i32, month: u8) -> Self {
        self.display_month = Some((year, month));
        self
    }

    /// Today's date in the user's time zone. The server HTML marks it and,
    /// without a value and `display_month`, shows its month, or the nearest
    /// month inside `min` and `max`. The script uses
    /// the date of the browser.
    pub fn today(mut self, date: CalendarDate) -> Self {
        self.today = Some(date);
        self
    }

    pub fn first_day_of_week(mut self, day: u8) -> Self {
        self.first_day_of_week = day;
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

/// Build a Material 3 HTML Docked Date Picker wrapped in `<surface-date-picker>`.
pub fn docked_date_picker<H: Host>(options: DockedDatePickerOptions<'_, H>) -> Option<Node<H>> {
    build_single_date_picker(
        options.id,
        options.name,
        options.label,
        options.value,
        options.min,
        options.max,
        options.display_month,
        options.today,
        options.first_day_of_week,
        options.open,
        options.supporting_text,
        options.error,
        options.disabled,
        options.required,
        options.density,
        options.on_change,
        options.data_attrs,
        false,
        None,
    )
}

// ---------------------------------------------------------------------------
// Date Range Picker
// ---------------------------------------------------------------------------

/// Options for a Material 3 HTML Date Range Picker (`<surface-date-picker>`).
#[non_exhaustive]
pub struct DateRangePickerOptions<'a, H: Host> {
    pub id: &'a str,
    pub start_name: &'a str,
    pub end_name: &'a str,
    pub label: &'a str,
    pub start: Option<CalendarDate>,
    pub end: Option<CalendarDate>,
    pub min: Option<CalendarDate>,
    pub max: Option<CalendarDate>,
    pub display_month: Option<(i32, u8)>,
    /// The date to mark as today in the server HTML. See [`Self::today`].
    pub today: Option<CalendarDate>,
    pub first_day_of_week: u8,
    pub open: bool,
    pub supporting_text: Option<&'a str>,
    pub error: Option<&'a str>,
    pub disabled: bool,
    pub required: bool,
    pub density: Option<Density>,
    pub on_change: Option<H::Handler>,
    pub data_attrs: Vec<(Cow<'static, str>, Cow<'static, str>)>,
    /// OK, Cancel and the input mode. See [`Self::confirm`].
    pub confirm: bool,
    pub texts: DatePickerTexts<'a>,
}

impl<'a, H: Host> DateRangePickerOptions<'a, H> {
    confirm_methods!();

    /// See [`DatePickerTexts::end_before_start_error`].
    pub fn end_before_start_error(mut self, text: &'a str) -> Self {
        self.texts.end_before_start_error = Some(text);
        self
    }

    pub fn new(id: &'a str, start_name: &'a str, end_name: &'a str, label: &'a str) -> Self {
        Self {
            id,
            start_name,
            end_name,
            label,
            start: None,
            end: None,
            min: None,
            max: None,
            display_month: None,
            today: None,
            first_day_of_week: 0,
            open: false,
            supporting_text: None,
            error: None,
            disabled: false,
            required: false,
            density: None,
            on_change: None,
            data_attrs: Vec::new(),
            confirm: false,
            texts: DatePickerTexts::default(),
        }
    }

    pub fn range(mut self, start: Option<CalendarDate>, end: Option<CalendarDate>) -> Self {
        self.start = start;
        self.end = end;
        self
    }

    pub fn min(mut self, date: CalendarDate) -> Self {
        self.min = Some(date);
        self
    }

    pub fn max(mut self, date: CalendarDate) -> Self {
        self.max = Some(date);
        self
    }

    pub fn display_month(mut self, year: i32, month: u8) -> Self {
        self.display_month = Some((year, month));
        self
    }

    /// Today's date in the user's time zone. The server HTML marks it and,
    /// without a value and `display_month`, shows its month, or the nearest
    /// month inside `min` and `max`. The script uses
    /// the date of the browser.
    pub fn today(mut self, date: CalendarDate) -> Self {
        self.today = Some(date);
        self
    }

    pub fn first_day_of_week(mut self, day: u8) -> Self {
        self.first_day_of_week = day;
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

/// Build a Material 3 HTML Date Range Picker wrapped in `<surface-date-picker>`.
pub fn date_range_picker<H: Host>(options: DateRangePickerOptions<'_, H>) -> Option<Node<H>> {
    if !is_valid_id(options.id)
        || options.start_name.trim().is_empty()
        || options.end_name.trim().is_empty()
        || options.label.trim().is_empty()
        || options.first_day_of_week > 6
    {
        return None;
    }
    if let (Some(min), Some(max)) = (options.min, options.max) {
        if min > max {
            return None;
        }
    }
    if let (Some(s), Some(e)) = (options.start, options.end) {
        if s > e {
            return None;
        }
    }

    let shown = resolve_display_month(
        options.display_month,
        options.start.or(options.end),
        options.today,
        (options.min, options.max),
    )?;
    let active_error = if options.disabled {
        None
    } else {
        options.error.filter(|s| !s.trim().is_empty())
    };
    let has_error = active_error.is_some();
    let support_text = active_error.or_else(|| options.supporting_text.filter(|s| !s.is_empty()));
    let support_id = support_text.map(|_| format!("{}-support", options.id));
    let panel_id = format!("{}-panel", options.id);

    let start_id = format!("{}-start", options.id);
    let end_id = format!("{}-end", options.id);

    let start_input = build_date_input(
        &start_id,
        options.start_name,
        options.start,
        options.min,
        options.max,
        options.disabled,
        options.required,
        has_error,
        support_id.as_deref(),
        None,
        "data-sm-date-start",
    );
    let end_input = build_date_input(
        &end_id,
        options.end_name,
        options.end,
        options.min,
        options.max,
        options.disabled,
        options.required,
        has_error,
        support_id.as_deref(),
        options.on_change,
        "data-sm-date-end",
    );

    let mut toggle = Element::new("button")
        .attr("type", "button")
        .attr("class", "sm-date-picker__toggle")
        .attr("aria-label", format!("Open {} calendar", options.label))
        .attr("aria-haspopup", "dialog")
        .flag("aria-expanded", options.open)
        .attr("aria-controls", panel_id.clone())
        .flag("data-sm-date-toggle", true)
        .child(icon_node(
            &outlined(const { MaterialSymbol::CalendarToday.outlined_path() }),
            Some("sm-date-picker__toggle-icon"),
        ));
    if options.disabled {
        toggle.push_flag("disabled", true);
    }

    let fields = Element::new("div")
        .attr(
            "class",
            "sm-date-picker__field sm-date-picker__field--range",
        )
        .child(
            Element::new("label")
                .attr("class", "sm-date-picker__label")
                .attr("for", start_id)
                .text(format!("{} start", options.label))
                .into_node(),
        )
        .child(start_input.into_node())
        .child(
            Element::new("label")
                .attr("class", "sm-date-picker__label")
                .attr("for", end_id)
                .text(format!("{} end", options.label))
                .into_node(),
        )
        .child(end_input.into_node())
        .child(toggle.into_node());

    let confirm = options.confirm.then(|| {
        let field = |part: &'static str, value| DraftField {
            id: format!("{}-field-{part}", options.id),
            label: format!("{} {part}", options.label),
            part,
            value,
        };
        ConfirmParts {
            texts: options.texts,
            fields: vec![field("start", options.start), field("end", options.end)],
            error_id: format!("{}-field-error", options.id),
        }
    });
    let confirms = confirm.is_some();

    let panel = build_calendar_panel(
        &panel_id,
        options.label,
        shown,
        options.today,
        options.first_day_of_week,
        options.start,
        options.end,
        options.min,
        options.max,
        options.open,
        true,
        confirm,
    );

    let mut classes = vec![
        "sm-date-picker",
        "sm-date-picker--range",
        "sm-date-picker--modal",
    ];
    if has_error {
        classes.push("sm-date-picker--error");
    }
    if options.disabled {
        classes.push("sm-date-picker--disabled");
    }
    if confirms {
        classes.push("sm-date-picker--confirm");
    }

    let mut root = Element::new("div")
        .attr("id", options.id.to_owned())
        .attr("class", classes.join(" "));
    root.push_density(options.density);
    root.push_data_attrs(options.data_attrs)?;
    root.push_child(fields.into_node());
    root.push_child(panel.into_node());

    if let (Some(text), Some(sid)) = (support_text, support_id) {
        root.push_child(
            Element::new("p")
                .attr("id", sid)
                .attr("class", "sm-date-picker__support")
                .text(text.to_owned())
                .into_node(),
        );
    }

    let mut host = Element::new("surface-date-picker")
        .attr("class", "sm-date-picker-host")
        .attr("data-sm-picker-mode", "range")
        .attr("data-sm-first-day", options.first_day_of_week.to_string());
    if let Some(today) = options.today {
        host.push_attr("data-sm-today", today.format_iso());
    }
    Some(host.child(root.into_node()).into_node())
}

#[allow(clippy::too_many_arguments)]
fn build_single_date_picker<H: Host>(
    id: &str,
    name: &str,
    label: &str,
    value: Option<CalendarDate>,
    min: Option<CalendarDate>,
    max: Option<CalendarDate>,
    display_month: Option<(i32, u8)>,
    today: Option<CalendarDate>,
    first_day_of_week: u8,
    open: bool,
    supporting_text: Option<&str>,
    error: Option<&str>,
    disabled: bool,
    required: bool,
    density: Option<Density>,
    on_change: Option<H::Handler>,
    data_attrs: Vec<(Cow<'static, str>, Cow<'static, str>)>,
    is_modal: bool,
    texts: Option<DatePickerTexts<'_>>,
) -> Option<Node<H>> {
    if !is_valid_id(id)
        || name.trim().is_empty()
        || label.trim().is_empty()
        || first_day_of_week > 6
    {
        return None;
    }
    if let (Some(lo), Some(hi)) = (min, max) {
        if lo > hi {
            return None;
        }
    }

    let shown = resolve_display_month(display_month, value, today, (min, max))?;
    let active_error = if disabled {
        None
    } else {
        error.filter(|s| !s.trim().is_empty())
    };
    let has_error = active_error.is_some();
    let support_text = active_error.or_else(|| supporting_text.filter(|s| !s.is_empty()));
    let support_id = support_text.map(|_| format!("{id}-support"));
    let input_id = format!("{id}-input");
    let panel_id = format!("{id}-panel");

    let input = build_date_input(
        &input_id,
        name,
        value,
        min,
        max,
        disabled,
        required,
        has_error,
        support_id.as_deref(),
        on_change,
        "data-sm-date-input",
    );

    let mut toggle = Element::new("button")
        .attr("type", "button")
        .attr("class", "sm-date-picker__toggle")
        .attr("aria-label", format!("Open {label} calendar"))
        .attr("aria-haspopup", "dialog")
        .flag("aria-expanded", open)
        .attr("aria-controls", panel_id.clone())
        .flag("data-sm-date-toggle", true)
        .child(icon_node(
            &outlined(const { MaterialSymbol::CalendarToday.outlined_path() }),
            Some("sm-date-picker__toggle-icon"),
        ));
    if disabled {
        toggle.push_flag("disabled", true);
    }

    let field = Element::new("div")
        .attr("class", "sm-date-picker__field")
        .child(
            Element::new("label")
                .attr("class", "sm-date-picker__label")
                .attr("for", input_id)
                .text(label.to_owned())
                .into_node(),
        )
        .child(
            Element::new("div")
                .attr("class", "sm-date-picker__control")
                .child(input.into_node())
                .child(toggle.into_node())
                .into_node(),
        );

    let confirm = texts.map(|texts| ConfirmParts {
        texts,
        fields: vec![DraftField {
            id: format!("{id}-field"),
            label: label.to_owned(),
            part: "date",
            value,
        }],
        error_id: format!("{id}-field-error"),
    });
    let confirms = confirm.is_some();

    let panel = build_calendar_panel(
        &panel_id,
        label,
        shown,
        today,
        first_day_of_week,
        value,
        None,
        min,
        max,
        open,
        is_modal,
        confirm,
    );

    let mode_class = if is_modal {
        "sm-date-picker--modal"
    } else {
        "sm-date-picker--docked"
    };
    let mut classes = vec!["sm-date-picker", mode_class];
    if open {
        classes.push("sm-date-picker--open");
    }
    if has_error {
        classes.push("sm-date-picker--error");
    }
    if disabled {
        classes.push("sm-date-picker--disabled");
    }
    if confirms {
        classes.push("sm-date-picker--confirm");
    }

    let mut root = Element::new("div")
        .attr("id", id.to_owned())
        .attr("class", classes.join(" "))
        .attr("data-sm-placement", "bottom-start");
    root.push_density(density);
    root.push_data_attrs(data_attrs)?;
    root.push_child(field.into_node());
    root.push_child(panel.into_node());

    if let (Some(text), Some(sid)) = (support_text, support_id) {
        root.push_child(
            Element::new("p")
                .attr("id", sid)
                .attr("class", "sm-date-picker__support")
                .text(text.to_owned())
                .into_node(),
        );
    }

    let mut host = Element::new("surface-date-picker")
        .attr("class", "sm-date-picker-host")
        .attr(
            "data-sm-picker-mode",
            if is_modal { "modal" } else { "docked" },
        )
        .attr("data-sm-first-day", first_day_of_week.to_string());
    if let Some(today) = today {
        host.push_attr("data-sm-today", today.format_iso());
    }
    Some(host.child(root.into_node()).into_node())
}

/// The month that the calendar shows, and whether it is the month of today.
#[derive(Clone, Copy)]
struct ShownMonth {
    year: i32,
    month: u8,
    /// No value and no `display_month`: the script shows the browser's month.
    follows_today: bool,
}

fn resolve_display_month(
    explicit: Option<(i32, u8)>,
    value: Option<CalendarDate>,
    today: Option<CalendarDate>,
    (min, max): (Option<CalendarDate>, Option<CalendarDate>),
) -> Option<ShownMonth> {
    let fixed = |(year, month)| ShownMonth {
        year,
        month,
        follows_today: false,
    };
    if let Some((year, month)) = explicit {
        return (1..=12).contains(&month).then(|| fixed((year, month)));
    }
    if let Some(date) = value {
        return Some(fixed((date.year, date.month)));
    }
    let (year, month) = today
        .map(|date| (date.year, date.month))
        .or_else(|| clock_seconds().map(utc_month))
        // No clock: a constant.
        .unwrap_or((2026, 12));
    // A month with no day inside `min` and `max` gives the nearest one with.
    let month_of = |date: CalendarDate| (date.year, date.month);
    let (year, month) = match (min.map(month_of), max.map(month_of)) {
        (Some(first), _) if (year, month) < first => first,
        (_, Some(last)) if (year, month) > last => last,
        _ => (year, month),
    };
    Some(ShownMonth {
        year,
        month,
        follows_today: true,
    })
}

/// Seconds since 1970-01-01 UTC. The one place that reads a clock.
/// `wasm32-unknown-unknown` has none.
fn clock_seconds() -> Option<u64> {
    #[cfg(test)]
    if let Some(seconds) = TEST_CLOCK.get() {
        return seconds;
    }
    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
    return None;
    #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|since| since.as_secs())
}

#[cfg(test)]
thread_local! {
    /// `Some` replaces the clock of the machine for the tests of this thread.
    static TEST_CLOCK: std::cell::Cell<Option<Option<u64>>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
fn set_test_clock(seconds: Option<u64>) {
    TEST_CLOCK.set(Some(seconds));
}

/// The Gregorian year and month of a Unix time, after Howard Hinnant's
/// `civil_from_days`.
fn utc_month(seconds: u64) -> (i32, u8) {
    let days = (seconds / 86_400) as i64 + 719_468;
    let era = days / 146_097;
    let day_of_era = days % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    // Months from March, so that the leap day is the last day.
    let march_month = (5 * day_of_year + 2) / 153;
    let month = if march_month < 10 {
        march_month + 3
    } else {
        march_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year as i32, month as u8)
}

#[allow(clippy::too_many_arguments)]
fn build_date_input<H: Host>(
    id: &str,
    name: &str,
    value: Option<CalendarDate>,
    min: Option<CalendarDate>,
    max: Option<CalendarDate>,
    disabled: bool,
    required: bool,
    has_error: bool,
    support_id: Option<&str>,
    on_change: Option<H::Handler>,
    marker_attr: &'static str,
) -> Element<H> {
    let mut input = Element::new("input")
        .attr("id", id.to_owned())
        .attr("class", "sm-date-picker__input")
        .attr("type", "date")
        .attr("name", name.to_owned())
        .flag(marker_attr, true);
    if let Some(d) = value {
        input.push_attr("value", d.format_iso());
    }
    if let Some(lo) = min {
        input.push_attr("min", lo.format_iso());
    }
    if let Some(hi) = max {
        input.push_attr("max", hi.format_iso());
    }
    if required {
        input.push_flag("required", true);
    }
    if disabled {
        input.push_flag("disabled", true);
    }
    if has_error {
        input.push_flag("aria-invalid", true);
    }
    if let Some(sid) = support_id {
        input.push_attr("aria-describedby", sid.to_owned());
    }
    if let Some(handler) = on_change {
        input.push_event(Event::Change, handler);
    }
    input
}

#[allow(clippy::too_many_arguments)]
fn build_calendar_panel<H: Host>(
    panel_id: &str,
    label: &str,
    shown: ShownMonth,
    today: Option<CalendarDate>,
    first_day_of_week: u8,
    selected_start: Option<CalendarDate>,
    selected_end: Option<CalendarDate>,
    min: Option<CalendarDate>,
    max: Option<CalendarDate>,
    open: bool,
    is_modal: bool,
    confirm: Option<ConfirmParts<'_>>,
) -> Element<H> {
    let ShownMonth {
        year,
        month,
        follows_today,
    } = shown;
    let month_title = format!("{} {year}", MONTH_NAMES[(month - 1) as usize]);

    let mut month_label = Element::new("span")
        .attr("class", "sm-date-picker__month-label")
        .attr("data-sm-year", year.to_string())
        .attr("data-sm-month", month.to_string())
        .text(month_title.clone());
    if follows_today {
        month_label.push_flag("data-sm-follows-today", true);
    }
    // The button opens the years. The live region is around it, since the
    // content of a button is presentational.
    let heading = Element::new("div")
        .attr("class", "sm-date-picker__heading")
        .attr("aria-live", "polite")
        .child(
            Element::new("button")
                .attr("type", "button")
                .attr("class", "sm-date-picker__title")
                .attr("aria-expanded", "false")
                .flag("data-sm-date-years", true)
                .child(month_label.into_node())
                .child(icon_node(
                    &IconSource::Symbol(MaterialSymbol::ArrowDropDown),
                    Some("sm-date-picker__title-icon"),
                ))
                .into_node(),
        );

    let nav = |label: &'static str, marker: &'static str, symbol: MaterialSymbol| {
        Element::new("button")
            .attr("type", "button")
            .attr("class", "sm-date-picker__nav")
            .attr("aria-label", label)
            .flag(marker, true)
            .child(icon_node(
                &IconSource::Symbol(symbol),
                Some("sm-date-picker__nav-icon"),
            ))
            .into_node()
    };
    let range_fields = confirm.as_ref().is_some_and(|c| c.fields.len() > 1);
    let mut header = Element::new("div")
        .attr("class", "sm-date-picker__header")
        .child(heading.into_node());
    if let Some(confirm) = &confirm {
        let default = if range_fields {
            "Enter dates"
        } else {
            "Enter date"
        };
        header.push_child(
            Element::new("span")
                .attr("class", "sm-date-picker__input-title")
                .flag("hidden", true)
                .text(text_or(confirm.texts.input_title, default))
                .into_node(),
        );
    }
    let mut header = header.child(
        Element::new("div")
            .attr("class", "sm-date-picker__nav-group")
            .child(nav(
                "Previous month",
                "data-sm-date-prev",
                MaterialSymbol::ChevronLeft,
            ))
            .child(nav(
                "Next month",
                "data-sm-date-next",
                MaterialSymbol::ChevronRight,
            ))
            .into_node(),
    );
    if let Some(confirm) = &confirm {
        header.push_child(mode_toggle(&confirm.texts));
    }

    let mut head_row = Element::new("tr");
    for offset in 0..7u8 {
        let idx = ((first_day_of_week + offset) % 7) as usize;
        let (short, full) = WEEKDAY_ABBRS[idx];
        head_row.push_child(
            Element::new("th")
                .attr("scope", "col")
                .attr("abbr", full)
                .attr("class", "sm-date-picker__weekday")
                .text(short)
                .into_node(),
        );
    }
    let thead = Element::new("thead").child(head_row.into_node());

    let total_days = days_in_month(year, month);
    let first_wd = CalendarDate::new(year, month, 1)
        .map(CalendarDate::weekday)
        .unwrap_or(0);
    let leading_blanks = (first_wd + 7 - first_day_of_week) % 7;

    // The Tab stop: the selected day, else today, else the first enabled day.
    let mut focus_day = [selected_start, today]
        .into_iter()
        .flatten()
        .find(|date| date.year == year && date.month == month && !is_out_of_bounds(*date, min, max))
        .map(|date| date.day);
    if focus_day.is_none() {
        for d in 1..=total_days {
            if let Some(cd) = CalendarDate::new(year, month, d) {
                if !is_out_of_bounds(cd, min, max) {
                    focus_day = Some(d);
                    break;
                }
            }
        }
    }

    let mut tbody = Element::new("tbody");
    let mut day_num: u8 = 1;
    let total_cells = leading_blanks as usize + total_days as usize;
    let rows = total_cells.div_ceil(7);

    for r in 0..rows {
        let mut tr = Element::new("tr");
        for c in 0..7usize {
            let cell_idx = r * 7 + c;
            if cell_idx < leading_blanks as usize || day_num > total_days {
                tr.push_child(
                    Element::new("td")
                        .attr("class", "sm-date-picker__cell sm-date-picker__cell--empty")
                        .into_node(),
                );
            } else {
                let d = day_num;
                day_num += 1;
                let date = CalendarDate {
                    year,
                    month,
                    day: d,
                };
                let disabled_day = is_out_of_bounds(date, min, max);
                let is_selected = selected_start == Some(date) || selected_end == Some(date);
                let in_range = match (selected_start, selected_end) {
                    (Some(s), Some(e)) => date > s && date < e,
                    _ => false,
                };

                let is_today = today == Some(date);
                let mut btn_classes = vec!["sm-date-picker__day"];
                if is_today {
                    btn_classes.push("sm-date-picker__day--today");
                }
                if is_selected {
                    btn_classes.push("sm-date-picker__day--selected");
                } else if in_range {
                    btn_classes.push("sm-date-picker__day--in-range");
                }

                // The button names the full date. `aria-selected` belongs to
                // the gridcell (WAI-ARIA grid pattern), not the button.
                let full_name = format!(
                    "{}, {} {d}, {year}",
                    WEEKDAY_ABBRS[date.weekday() as usize % 7].1,
                    MONTH_NAMES[(month - 1) as usize]
                );
                let mut btn = Element::new("button")
                    .attr("type", "button")
                    .attr("class", btn_classes.join(" "))
                    .attr("data-sm-date", date.format_iso())
                    .attr("aria-label", full_name)
                    .attr("tabindex", if focus_day == Some(d) { "0" } else { "-1" })
                    .text(d.to_string());
                if is_today {
                    btn.push_attr("aria-current", "date");
                }
                if disabled_day {
                    btn.push_flag("disabled", true);
                }

                tr.push_child(
                    Element::new("td")
                        .attr("class", "sm-date-picker__cell")
                        .attr("role", "gridcell")
                        .attr("aria-selected", if is_selected { "true" } else { "false" })
                        .child(btn.into_node())
                        .into_node(),
                );
            }
        }
        tbody.push_child(tr.into_node());
    }

    let grid = Element::new("table")
        .attr("class", "sm-date-picker__grid")
        .attr("role", "grid")
        .attr("aria-label", month_title)
        .child(thead.into_node())
        .child(tbody.into_node());

    let action = |marker: &'static str, text: String| {
        Element::new("button")
            .attr("type", "button")
            .attr("class", "sm-date-picker__action-btn")
            .flag(marker, true)
            .text(text)
    };
    let dismiss = match &confirm {
        Some(confirm) => text_or(confirm.texts.cancel_label, "Cancel"),
        None => "Close".to_owned(),
    };
    let mut footer = Element::new("div")
        .attr("class", "sm-date-picker__actions")
        .child(action("data-sm-date-close", dismiss).into_node());
    if let Some(confirm) = &confirm {
        let label = text_or(confirm.texts.confirm_label, "OK");
        let mut ok = action("data-sm-date-confirm", label);
        if !confirm.complete(min, max) {
            ok.push_flag("disabled", true);
        }
        footer.push_child(ok.into_node());
    }

    let mut body = Element::new("div")
        .attr("class", "sm-date-picker__body")
        .child(grid.into_node());
    if let Some(confirm) = confirm {
        body.push_child(draft_fields(confirm, min, max));
    }

    let surface = Element::new("div")
        .attr("class", "sm-date-picker__surface")
        .child(header.into_node())
        // The years cover this box, so the panel keeps its size.
        .child(body.into_node())
        .child(footer.into_node());

    if is_modal {
        let mut dlg = Element::new("dialog")
            .attr("id", panel_id.to_owned())
            .attr("class", "sm-date-picker__dialog")
            .attr("aria-label", format!("Choose {label}"))
            .child(surface.into_node());
        if open {
            dlg.push_flag("open", true);
        }
        dlg
    } else {
        let mut panel = Element::new("div")
            .attr("id", panel_id.to_owned())
            .attr("class", "sm-date-picker__panel")
            .attr("role", "dialog")
            .attr("aria-label", format!("Choose {label}"))
            .child(surface.into_node());
        if !open {
            panel.push_flag("hidden", true);
        }
        panel
    }
}

/// The toggle between the days and the fields. The script swaps its name.
fn mode_toggle<H: Host>(texts: &DatePickerTexts<'_>) -> Node<H> {
    let to_input = text_or(texts.input_mode_label, "Switch to text input");
    let to_calendar = text_or(texts.calendar_mode_label, "Switch to calendar");
    let icon = |path: &'static str, class: &'static str| icon_node(&outlined(path), Some(class));
    Element::new("button")
        .attr("type", "button")
        .attr("class", "sm-date-picker__mode")
        .attr("aria-label", to_input.clone())
        .flag("data-sm-date-mode", true)
        .attr("data-sm-label-input", to_input)
        .attr("data-sm-label-calendar", to_calendar)
        .child(icon(
            const { MaterialSymbol::Edit.outlined_path() },
            "sm-date-picker__mode-icon sm-date-picker__mode-edit",
        ))
        .child(icon(
            const { MaterialSymbol::CalendarToday.outlined_path() },
            "sm-date-picker__mode-icon sm-date-picker__mode-calendar",
        ))
        .into_node()
}

/// The fields of the input mode, hidden until the toggle. They have no `name`,
/// and `form=""` keeps them out of each form: they are never sent, stop no
/// submit and submit nothing on Enter.
fn draft_fields<H: Host>(
    confirm: ConfirmParts<'_>,
    min: Option<CalendarDate>,
    max: Option<CalendarDate>,
) -> Node<H> {
    let texts = confirm.texts;
    let mut fields = Element::new("div")
        .attr("class", "sm-date-picker__fields")
        .flag("hidden", true)
        .attr(
            "data-sm-error-empty",
            text_or(texts.empty_date_error, "Enter a date"),
        )
        .attr(
            "data-sm-error-incomplete",
            text_or(texts.incomplete_date_error, "Enter a complete date"),
        )
        .attr(
            "data-sm-error-min",
            text_or(texts.min_date_error, "Choose a date from {date}."),
        )
        .attr(
            "data-sm-error-max",
            text_or(texts.max_date_error, "Choose a date up to {date}."),
        );
    if confirm.fields.len() > 1 {
        fields.push_attr(
            "data-sm-error-order",
            text_or(
                texts.end_before_start_error,
                "Choose an end date on or after the start date.",
            ),
        );
    }
    for field in confirm.fields {
        let mut input = Element::new("input")
            .attr("id", field.id.clone())
            .attr("class", "sm-date-picker__field-input")
            .attr("type", "date")
            .attr("form", "")
            .attr("data-sm-date-field", field.part);
        for (name, date) in [("value", field.value), ("min", min), ("max", max)] {
            if let Some(date) = date {
                input.push_attr(name, date.format_iso());
            }
        }
        fields.push_child(
            Element::new("div")
                .attr("class", "sm-date-picker__input-field")
                .child(
                    Element::new("label")
                        .attr("for", field.id)
                        .text(field.label)
                        .into_node(),
                )
                .child(input.into_node())
                .into_node(),
        );
    }
    fields
        .child(
            Element::new("p")
                .attr("id", confirm.error_id)
                .attr("class", "sm-date-picker__field-error")
                .attr("aria-live", "polite")
                .into_node(),
        )
        .into_node()
}

fn is_out_of_bounds(
    date: CalendarDate,
    min: Option<CalendarDate>,
    max: Option<CalendarDate>,
) -> bool {
    min.is_some_and(|lo| date < lo) || max.is_some_and(|hi| date > hi)
}

#[cfg(test)]
mod tests;
