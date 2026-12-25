use surface_material_html::{select, Node, Plain, SelectOption, SelectOptions};

pub fn period_select() -> Node<Plain> {
    let options = SelectOptions::new("period", "period", "Report period")
        .placeholder("Choose a period")
        .option("daily", "Daily")
        .option("weekly", "Weekly");
    let monthly = SelectOption::new("monthly", "Monthly");
    //@ options
    select::<Plain>(options.select_option(monthly)).expect("valid select")
}
