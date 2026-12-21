//! drawer: the modal navigation drawer is a `<dialog>` (issue 509). The rules
//! that reset the `<dialog>` of the browser keep the look, and without the
//! script a server-open one is in the page flow. Keys and pointer input are in
//! `scripts/lib/drawer.mjs`.

use surface_material_html::{
    nav_drawer, Href, NavDestination, NavDrawerOptions, NavDrawerSection, Node, Plain,
};
use surface_material_tokens::MaterialSymbol;

use crate::case::{role_at, Check, Expect, Family, Rule, DARK, LIGHT, RTL, SCHEMES};

const MODAL: Rule = Rule::met("Modal dialog: scrim and panel stay inside it");
const NO_SCRIPT: Rule = Rule::met("Without the script: in the page flow, no scrim");

fn drawer() -> Node<Plain> {
    let destination = NavDestination::new(
        "dr-home",
        "Home",
        Href::new("#go").expect("a valid href"),
        MaterialSymbol::Home,
    );
    nav_drawer(
        NavDrawerOptions::modal("dr", "Main")
            .open(true)
            .section(NavDrawerSection::new([destination])),
    )
    .expect("a valid drawer")
}

fn style(prop: &'static str, equals: &'static str) -> Expect {
    Expect::Style { prop, equals }
}

pub fn family() -> Family {
    let mut f = Family::new("drawer");
    f.page("drawer-modal", &[drawer()]);
    f.page_without_script("drawer-static", &[drawer()]);

    const CLEAR: &str = "rgba(0, 0, 0, 0)";
    let modal =
        |id: &str, selector: &str, expect| Check::new(MODAL, id, "drawer-modal", selector, expect);
    f.check(modal("drawer-is-modal", "#dr", Expect::Matches(":modal")));
    f.check(modal(
        "drawer-border",
        "#dr",
        Expect::px("border-top-width", 0.0),
    ));
    f.check(modal(
        "drawer-padding",
        "#dr",
        Expect::px("padding-top", 0.0),
    ));
    f.check(modal("drawer-fill", "#dr", style("background-color", CLEAR)).modes(SCHEMES));
    f.check(
        modal("drawer-backdrop", "#dr", style("background-color", CLEAR))
            .pseudo("::backdrop")
            .modes(SCHEMES),
    );
    // The whole window, 1280 by 800 in the runner, or at least that wide.
    f.check(modal(
        "drawer-window",
        "#dr",
        Expect::at_least("rect.width", 390.0),
    ));
    f.check(
        modal(
            "drawer-scrim",
            "#dr .sm-drawer__scrim",
            Expect::color("background-color", role_at("scrim", 0.32)),
        )
        .modes(&[LIGHT, DARK]),
    );
    f.check(
        modal(
            "drawer-width",
            "#dr .sm-drawer__panel",
            Expect::px("rect.width", 300.0),
        )
        .modes(&[LIGHT, RTL]),
    );
    f.check(modal(
        "drawer-start",
        "#dr .sm-drawer__panel",
        Expect::px("rect.left", 0.0),
    ));
    f.check(modal(
        "drawer-top",
        "#dr .sm-drawer__panel",
        Expect::px("rect.top", 0.0),
    ));
    f.check(modal(
        "drawer-shape",
        "#dr .sm-drawer__panel",
        style("border-top-right-radius", "16px"),
    ));

    let flow = |id: &str, selector: &str, expect| {
        Check::new(NO_SCRIPT, id, "drawer-static", selector, expect)
    };
    f.check(flow(
        "drawer-static-position",
        "#dr",
        style("position", "static"),
    ));
    f.check(flow(
        "drawer-static-margin",
        "#dr",
        Expect::px("margin-left", 0.0),
    ));
    f.check(flow(
        "drawer-static-border",
        "#dr",
        Expect::px("border-top-width", 0.0),
    ));
    f.check(
        flow(
            "drawer-static-width",
            "#dr",
            Expect::px("rect.width", 300.0),
        )
        .modes(&[LIGHT, RTL]),
    );
    f.check(flow(
        "drawer-static-panel",
        "#dr .sm-drawer__panel",
        style("position", "relative"),
    ));
    f.check(flow(
        "drawer-static-scrim",
        "#dr .sm-drawer__scrim",
        style("display", "none"),
    ));
    f
}
