//! Pages and cases of the HTML computed style check (issue 505).
//!
//! `cargo run -p surface-material-html --example style_check -- <dir>` writes
//! one HTML file for each page and `cases.json` into `<dir>`.
//! `node scripts/material-style-probe.mjs <dir>` runs them in headless Chrome.
//! See `docs/verification.md`, "HTML computed style check".

mod adaptive_nav;
mod case;
mod date_picker;
mod dialog;
mod drawer;
mod extended_fab;
mod fab_close;
mod forced_colors;
mod list;
mod menu;
mod progress;
mod rtl;
mod scroll_field;
mod shared;
mod sheet;
mod slider;
mod snackbar;
mod state_rules;
mod switch;
mod tabs;
mod text_field;
mod time_picker;
mod tooltip;
mod values_581;

use std::{env, error::Error, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let dir = PathBuf::from(
        env::args()
            .nth(1)
            .ok_or("usage: style_check <output dir>")?,
    );
    // One line for each family.
    let families = [
        text_field::family(),
        time_picker::family(),
        switch::family(),
        dialog::family(),
        drawer::family(),
        sheet::family(),
        menu::family(),
        tabs::family(),
        snackbar::family(),
        progress::family(),
        list::family(),
        tooltip::family(),
        slider::family(),
        extended_fab::family(),
        fab_close::family(),
        forced_colors::family(),
        rtl::family(),
        scroll_field::family(),
        state_rules::family(),
        date_picker::family(),
        values_581::family(),
        adaptive_nav::family(),
        // Uses the pages above.
        shared::family(),
    ];
    fs::create_dir_all(&dir)?;
    case::write(&dir, &families)
}
