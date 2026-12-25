//! A symbol is a constant that carries its data (issue 640,
//! `docs/decisions/0009-icons-as-constants.md`).

use std::collections::HashSet;
use std::mem::size_of;

use surface_material_tokens::MaterialSymbol;

#[test]
fn a_symbol_is_one_reference() {
    assert_eq!(size_of::<MaterialSymbol>(), size_of::<usize>());
    assert_eq!(size_of::<Option<MaterialSymbol>>(), size_of::<usize>());
}

#[test]
fn a_constant_is_a_pattern() {
    let kind = |symbol| match symbol {
        MaterialSymbol::Add => 1,
        MaterialSymbol::ArrowBack | MaterialSymbol::ArrowForward => 2,
        _ => 0,
    };
    assert_eq!(kind(MaterialSymbol::Add), 1);
    assert_eq!(kind(MaterialSymbol::ArrowForward), 2);
    assert_eq!(kind(MaterialSymbol::Close), 0);
    assert_eq!(MaterialSymbol::from_name("add").map(kind), Some(1));
}

#[test]
fn the_index_is_the_place_in_all_and_in_the_tables() {
    for (index, symbol) in MaterialSymbol::ALL.into_iter().enumerate() {
        assert_eq!(symbol.index(), index);
        let tables = surface_material_tokens::symbols::OUTLINED;
        assert_eq!(tables[index], symbol.outlined_path());
        assert_eq!(
            surface_material_tokens::symbols::FILLED[index],
            symbol.filled_path()
        );
    }
}

/// As the derived traits of the enum did: the order is the order of the names,
/// and `Debug` writes the name of the constant.
#[test]
fn order_hash_and_debug_are_as_before() {
    let mut sorted = MaterialSymbol::ALL;
    sorted.sort();
    assert_eq!(sorted, MaterialSymbol::ALL);
    assert!(MaterialSymbol::Add < MaterialSymbol::AddCircle);
    assert_eq!(HashSet::from(MaterialSymbol::ALL).len(), 109);
    assert_eq!(format!("{:?}", MaterialSymbol::Add), "Add");
    assert_eq!(
        format!("{:?}", Some(MaterialSymbol::KeyboardArrowDown)),
        "Some(KeyboardArrowDown)"
    );
}

/// The list of `docs/md3-ux-contract.md`, "Mirrored symbols".
#[test]
fn the_data_says_which_symbols_mirror() {
    let mirrored: Vec<&str> = MaterialSymbol::ALL
        .into_iter()
        .filter(|symbol| symbol.mirrors_in_rtl())
        .map(MaterialSymbol::name)
        .collect();
    assert_eq!(
        mirrored,
        [
            "arrow_back",
            "arrow_forward",
            "chevron_left",
            "chevron_right",
            "label",
            "list",
            "open_in_new",
            "redo",
            "send",
            "sort",
            "undo",
        ]
    );
}
