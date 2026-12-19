//! Display name and group of each family in `docs/material-coverage.json`.
//! The groups follow the token files of `surface-material-tokens`.

pub struct Group {
    pub id: &'static str,
    pub name: &'static str,
}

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

pub const FAMILIES: [Family; 0] = [];
