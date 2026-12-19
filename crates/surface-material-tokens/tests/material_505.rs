//! Issue #505. Numbers that the HTML computed style check reads.
//!
//! Sources, androidx commit `2a557f0e20dbad3033b81022a291279effeead1d`,
//! `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3`:
//! - `TabRow.kt`: the primary indicator takes the content width less 2 on each
//!   side and is at least 24 wide. The canvas (`tab_bar/motion.rs`) does the same.
//! - `tokens/ExtendedFabMediumTokens.kt` and `tokens/ExtendedFabLargeTokens.kt`:
//!   leading and trailing space, icon label space and label text font. The
//!   canvas (`extended_fab.rs`) uses the same space and gap.

use surface_material_tokens::components::{fab, tabs};
use surface_material_tokens::typography::TypeRole;

#[test]
fn primary_tab_indicator_follows_the_content() {
    assert_eq!(tabs::PRIMARY_INDICATOR_MIN_WIDTH, 24.);
    assert_eq!(tabs::PRIMARY_INDICATOR_INSET, 2.);
}

#[test]
fn medium_extended_fab_space_gap_and_type() {
    assert_eq!(fab::EXTENDED_MEDIUM_PADDING_INLINE, 26.);
    assert_eq!(fab::EXTENDED_MEDIUM_GAP, 12.);
    assert_eq!(fab::EXTENDED_MEDIUM_TYPE_ROLE, TypeRole::TitleLarge);
}

#[test]
fn large_extended_fab_space_gap_and_type() {
    assert_eq!(fab::EXTENDED_LARGE_PADDING_INLINE, 28.);
    assert_eq!(fab::EXTENDED_LARGE_GAP, 16.);
    assert_eq!(fab::EXTENDED_LARGE_TYPE_ROLE, TypeRole::HeadlineSmall);
}
