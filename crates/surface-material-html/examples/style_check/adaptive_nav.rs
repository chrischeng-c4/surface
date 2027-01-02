//! Adaptive rail and bottom navigation recipe in `app_scaffold` (issue 444).
//!
//! `adaptive-navigation.css` holds the host recipe that shows the rail on wide
//! screens and the bottom bar on compact screens. `tests/adaptive_nav_444.rs`
//! verifies it matches the CSS block in `docs/material-web/navigation.md`.
//! Interactive resize, focus, drawer, AX-tree, CSP, and no-JS checks run in
//! `scripts/lib/adaptive-navigation.mjs` via `scripts/elements-js-probe.mjs`.

use surface_material_html::{
    app_scaffold, icon_button, nav_bar, nav_drawer, nav_rail, table, top_app_bar,
    AppScaffoldOptions, ButtonAction, Href, IconButtonOptions, NavBarOptions, NavDestination,
    NavDrawerOptions, NavDrawerSection, NavRailOptions, Node, Plain, TableColumn, TableOptions,
    TableRow, TopAppBarOptions,
};
use surface_material_tokens::MaterialSymbol;

use crate::case::{Check, Expect, Family, Relation, Rule, LIGHT, NARROW, RTL};

const RECIPE: &str = include_str!("adaptive-navigation.css");
const BASE_CSS: &str = "body { margin: 0; padding: 0; }";

const WIDE: Rule = Rule::met("Adaptive navigation: rail shown and bar hidden above breakpoint");
const COMPACT: Rule =
    Rule::met("Adaptive navigation: bar sticky at bottom and rail hidden at or below breakpoint");
const RTL_RULE: Rule = Rule::met("Adaptive navigation, right-to-left: rail sits on the right");

fn destinations(prefix: &'static str) -> Vec<NavDestination<'static>> {
    let items = [
        (
            "overview",
            "Overview",
            "/overview.html",
            MaterialSymbol::Home,
            true,
        ),
        ("nodes", "Nodes", "/nodes.html", MaterialSymbol::List, false),
        (
            "events",
            "Events",
            "/events.html",
            MaterialSymbol::Notifications,
            false,
        ),
        (
            "settings",
            "Settings",
            "/settings.html",
            MaterialSymbol::Settings,
            false,
        ),
    ];
    items
        .into_iter()
        .map(|(slug, label, href, icon, active)| {
            let id = Box::leak(format!("{prefix}-{slug}").into_boxed_str());
            NavDestination::new(id, label, Href::new(href).expect("valid href"), icon)
                .active(active)
        })
        .collect()
}

fn cell(text: String) -> Vec<Node<Plain>> {
    vec![Node::text(text)]
}

fn data_table() -> Node<Plain> {
    let columns = [
        TableColumn::new("col-node", "Node"),
        TableColumn::new("col-region", "Region"),
        TableColumn::new("col-status", "Status"),
        TableColumn::new("col-cpu", "CPU utilization"),
        TableColumn::new("col-memory", "Memory allocation"),
        TableColumn::new("col-disk", "Disk throughput"),
        TableColumn::new("col-network", "Network latency"),
        TableColumn::new("col-uptime", "Uptime summary"),
        TableColumn::new("col-notes", "Operational notes"),
    ];
    let rows = (1..=32).map(|i| {
        let id = Box::leak(format!("row-{i}").into_boxed_str());
        TableRow::new(
            id,
            [
                cell(format!("worker-{i:02}.example.internal")),
                cell("ap-northeast-1a".to_owned()),
                cell("Healthy".to_owned()),
                cell(format!("{}%", 18 + (i * 7) % 60)),
                cell(format!("{}.4 GiB / 64.0 GiB", 12 + (i * 3) % 40)),
                cell(format!(
                    "{} MB/s read / {} MB/s write",
                    40 + i,
                    15 + (i % 12)
                )),
                cell(format!("{}.{} ms p99", 4 + (i % 5), i % 10)),
                cell(format!("{}d {}h", 14 + i, i % 24)),
                cell(format!(
                    "Primary console shard row {i} with long text to force overflow"
                )),
            ],
        )
    });
    table(
        TableOptions::new("nodes-table", "Cluster nodes")
            .show_caption(true)
            .columns(columns)
            .rows(rows),
    )
    .expect("valid table")
}

pub fn page_nodes() -> Vec<Node<Plain>> {
    let menu_button = icon_button::<Plain>(
        IconButtonOptions::new(
            "drawer-toggle",
            "Open navigation menu",
            MaterialSymbol::Menu,
            ButtonAction::Script,
        )
        .data("data-sm-drawer-toggle", "console-drawer"),
    )
    .expect("valid drawer toggle");

    let header = top_app_bar::<Plain>(
        TopAppBarOptions::new("console-bar", "Console").leading(vec![menu_button]),
    )
    .expect("valid top app bar");

    let rail = nav_rail::<Plain>(
        NavRailOptions::new("primary-rail", "Primary navigation")
            .destinations(destinations("rail")),
    )
    .expect("valid nav rail");

    let bar = nav_bar::<Plain>(
        NavBarOptions::new("primary-bar", "Primary navigation").destinations(destinations("bar")),
    )
    .expect("valid nav bar");

    let scaffold = app_scaffold::<Plain>(
        AppScaffoldOptions::new("console", vec![data_table()])
            .data("data-adaptive-nav", "true")
            .top_bar(vec![header])
            .navigation(vec![rail, bar]),
    )
    .expect("valid scaffold");

    let drawer = nav_drawer::<Plain>(
        NavDrawerOptions::modal("console-drawer", "More navigation")
            .section(NavDrawerSection::new(destinations("drawer"))),
    )
    .expect("valid modal drawer");

    vec![scaffold, drawer]
}

fn style(prop: &'static str, equals: &'static str) -> Expect {
    Expect::Style { prop, equals }
}

pub fn family() -> Family {
    let mut f = Family::new("adaptive-nav");
    let css = format!("{BASE_CSS}\n{RECIPE}");
    f.page_with_css("adaptive-nav", &css, &page_nodes());

    f.check(
        Check::new(
            WIDE,
            "wide-rail-shown",
            "adaptive-nav",
            "#primary-rail",
            style("display", "flex"),
        )
        .modes(&[LIGHT]),
    );
    f.check(
        Check::new(
            WIDE,
            "wide-bar-hidden",
            "adaptive-nav",
            "#primary-bar",
            style("display", "none"),
        )
        .modes(&[LIGHT]),
    );
    f.check(
        Check::new(
            WIDE,
            "wide-no-sideways-scroll",
            "adaptive-nav",
            "html",
            Expect::NoSidewaysScroll,
        )
        .modes(&[LIGHT]),
    );

    f.check(
        Check::new(
            COMPACT,
            "compact-rail-hidden",
            "adaptive-nav",
            "#primary-rail",
            style("display", "none"),
        )
        .modes(&[NARROW]),
    );
    f.check(
        Check::new(
            COMPACT,
            "compact-bar-shown",
            "adaptive-nav",
            "#primary-bar",
            style("display", "flex"),
        )
        .modes(&[NARROW]),
    );
    f.check(
        Check::new(
            COMPACT,
            "compact-nav-sticky",
            "adaptive-nav",
            ".sm-scaffold__nav",
            style("position", "sticky"),
        )
        .modes(&[NARROW]),
    );
    f.check(
        Check::new(
            COMPACT,
            "compact-no-sideways-scroll",
            "adaptive-nav",
            "html",
            Expect::NoSidewaysScroll,
        )
        .modes(&[NARROW]),
    );

    f.check(
        Check::new(
            RTL_RULE,
            "rtl-main-left-of-rail",
            "adaptive-nav",
            "#console-main",
            Expect::Position {
                relation: Relation::LeftOf,
                other: "#primary-rail",
            },
        )
        .modes(&[RTL]),
    );
    f
}
