//! Display name and group of each family in `docs/material-coverage.json`.
//! The groups follow the token files of `surface-material-tokens`.

pub struct Group {
    pub id: &'static str,
    pub name: &'static str,
}

/// The family that the home page links to.
pub const FEATURED: &str = "buttons";

pub const GROUPS: [Group; 6] = [
    Group {
        id: "actions",
        name: "Actions",
    },
    Group {
        id: "inputs",
        name: "Selection & Input",
    },
    Group {
        id: "containment",
        name: "Containment, Menu, Search & Overlay",
    },
    Group {
        id: "navigation",
        name: "Navigation & Bar",
    },
    Group {
        id: "communication",
        name: "Communication & Data",
    },
    Group {
        id: "pickers",
        name: "Pickers",
    },
];

pub struct Family {
    pub id: &'static str,
    pub name: &'static str,
    pub group: &'static str,
}

const fn family(id: &'static str, name: &'static str, group: &'static str) -> Family {
    Family { id, name, group }
}

pub const FAMILIES: [Family; 40] = [
    family(FEATURED, "Buttons", "actions"),
    family("icon-buttons", "Icon buttons", "actions"),
    family("segmented-buttons", "Segmented buttons", "actions"),
    family("button-groups", "Button groups", "actions"),
    family("split-button", "Split button", "actions"),
    family(
        "floating-action-button",
        "Floating action button",
        "actions",
    ),
    family("extended-fab", "Extended fab", "actions"),
    family("fab-menu", "Fab menu", "actions"),
    family("text-fields", "Text fields", "inputs"),
    family("checkbox", "Checkbox", "inputs"),
    family("radio-button", "Radio button", "inputs"),
    family("switch", "Switch", "inputs"),
    family("select", "Select", "inputs"),
    family("sliders", "Sliders", "inputs"),
    family("chips", "Chips", "inputs"),
    family("scroll-fields", "Scroll fields", "inputs"),
    family("cards", "Cards", "containment"),
    family("menus", "Menus", "containment"),
    family("search", "Search", "containment"),
    family("dialogs", "Dialogs", "containment"),
    family("bottom-sheets", "Bottom sheets", "containment"),
    family("side-sheets", "Side sheets", "containment"),
    family("carousel", "Carousel", "containment"),
    family("divider", "Divider", "containment"),
    family("lists", "Lists", "containment"),
    family("tooltips", "Tooltips", "containment"),
    family("app-bars", "App bars", "navigation"),
    family("navigation-bar", "Navigation bar", "navigation"),
    family("navigation-rail", "Navigation rail", "navigation"),
    family("navigation-drawer", "Navigation drawer", "navigation"),
    family("tabs", "Tabs", "navigation"),
    family("toolbars", "Toolbars", "navigation"),
    family("badges", "Badges", "communication"),
    family("banner", "Banner", "communication"),
    family("snackbar", "Snackbar", "communication"),
    family(
        "progress-indicators",
        "Progress indicators",
        "communication",
    ),
    family("loading-indicator", "Loading indicator", "communication"),
    family("table", "Table", "communication"),
    family("date-pickers", "Date pickers", "pickers"),
    family("time-pickers", "Time pickers", "pickers"),
];
