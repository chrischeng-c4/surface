//! Issue 444: adaptive navigation rail and bottom bar CSS recipe.
//!
//! `tests/fixtures/adaptive_nav_444.html` is rendered from public builders;
//! `scripts/lib/adaptive-navigation.mjs` drives it in headless Chrome.
//! Set `UPDATE_FIXTURES=1` to rewrite the fixture file.

use std::{env, fs, path::Path};

use surface_material_html::{
    app_scaffold, icon_button, nav_bar, nav_drawer, nav_rail, render_node, table, top_app_bar,
    AppScaffoldOptions, ButtonAction, Href, IconButtonOptions, NavBarOptions, NavDestination,
    NavDrawerOptions, NavDrawerSection, NavRailOptions, Node, Plain, TableColumn, TableOptions,
    TableRow, TopAppBarOptions,
};
use surface_material_tokens::MaterialSymbol;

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

fn build_fixture() -> String {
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

    format!("{}{}\n", render_node(&scaffold), render_node(&drawer))
}

#[test]
fn adaptive_nav_fixture_matches_builders_and_has_no_inline_styles() {
    let rendered = build_fixture();
    assert!(
        !rendered.contains("style=\""),
        "fixture must not emit inline style attributes"
    );
    assert!(
        rendered.contains("data-adaptive-nav=\"true\""),
        "fixture must opt into the adaptive nav recipe"
    );
    assert!(rendered.contains("href=\"#console-main\""));
    assert!(rendered.contains("id=\"primary-rail\""));
    assert!(rendered.contains("id=\"primary-bar\""));
    assert!(rendered.contains("id=\"console-drawer\""));
    let nav_slot_end = rendered
        .find("</nav></div><main")
        .expect("scaffold nav slot ends before main");
    let drawer_pos = rendered
        .find("id=\"console-drawer\"")
        .expect("modal drawer present");
    assert!(
        drawer_pos > nav_slot_end,
        "modal drawer must sit outside the scaffold nav slot"
    );

    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/adaptive_nav_444.html");
    if env::var_os("UPDATE_FIXTURES").is_some() {
        fs::write(&path, &rendered).expect("write adaptive_nav_444.html");
    }
    let expected = fs::read_to_string(&path).expect("read tests/fixtures/adaptive_nav_444.html");
    assert_eq!(
        rendered, expected,
        "run with UPDATE_FIXTURES=1 to refresh adaptive_nav_444.html"
    );
}

#[test]
fn adaptive_nav_recipe_css_matches_docs() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let recipe_css =
        fs::read_to_string(manifest_dir.join("examples/style_check/adaptive-navigation.css"))
            .expect("read examples/style_check/adaptive-navigation.css");
    let docs = fs::read_to_string(manifest_dir.join("../../docs/material-web/navigation.md"))
        .expect("read docs/material-web/navigation.md");

    let marker = "## Rail on wide screens, bar on compact screens";
    let section = docs
        .split_once(marker)
        .expect("navigation.md must contain adaptive rail/bar section")
        .1;
    let block = section
        .split_once("```css\n")
        .expect("section must contain a css code block")
        .1
        .split_once("```")
        .expect("css code block must close")
        .0;

    assert_eq!(
        block, recipe_css,
        "docs/material-web/navigation.md CSS recipe must match examples/style_check/adaptive-navigation.css"
    );
}
