use surface_app::View;
use surface_material::{SelectMeasurement, SelectOption, SelectOptions, Theme};

pub fn period_select<M: Clone + 'static>(
    width: f32,
    selected: Option<&str>,
    open: bool,
    on_open: impl Fn(bool) -> M,
    on_select: impl Fn(&str) -> M,
    measurement: &SelectMeasurement,
) -> View<M> {
    let theme = Theme::light();
    let options = SelectOptions::new("period", "Report period")
        .with_placeholder("Choose a period")
        .with_selected(selected)
        .with_open(open)
        .with_width(width);
    let daily = SelectOption::new("daily", "Daily");
    let weekly = SelectOption::new("weekly", "Weekly");
    let monthly = SelectOption::new("monthly", "Monthly");
    //@ options
    theme.select(
        options,
        [daily, weekly, monthly],
        on_open(!open),
        on_select,
        on_open(false),
        measurement,
    )
}
