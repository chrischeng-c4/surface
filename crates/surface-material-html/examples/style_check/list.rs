//! list: rules of `docs/material-web/containment-extended.md`. No cases yet.
//!
//! - planned: Row hit area: a click anywhere on a row runs its action; a slot control keeps its own click
//! - planned: Tab stops: the larger hit area adds no element and no Tab stop
//! - planned: Focus ring: 3 around the whole row, also under the pointer
//! - planned: Nested rows: the hit area ends at the row
//! - met: Disabled: no part of the row activates

use crate::case::Family;

pub fn family() -> Family {
    Family::new("list")
}
