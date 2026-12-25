//! Raw SVG path strings for the 109 built-in Material Symbols icons.
//!
//! Path data comes from Material Symbols Outlined (24 px, weight 400, grade 0)
//! in the `0 -960 960 960` SVG view box.
//!
//! Each symbol is a constant that carries its data, so a program holds only the
//! paths of the symbols that it names (`docs/decisions/0009-icons-as-constants.md`).

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};

mod data;

/// A built-in Material Symbols icon. Each constant is named after its Material
/// Symbols name: `arrow_back` is [`MaterialSymbol::ArrowBack`].
///
/// [`ALL`](Self::ALL) and [`from_name`](Self::from_name) bring the paths of all
/// symbols into the program. To pick an icon at run time and keep the program
/// small, search a list of the symbols that it can pick.
// `PartialEq` and `Eq` are derived, so that a constant can be a pattern.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct MaterialSymbol(&'static SymbolData);

/// The data of one symbol.
#[derive(PartialEq, Eq)]
struct SymbolData {
    index: u8,
    name: &'static str,
    outlined: &'static str,
    /// `None` where the filled form equals the outlined form.
    filled: Option<&'static str>,
    mirrors_in_rtl: bool,
}

/// The order of the names.
impl Ord for MaterialSymbol {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.index.cmp(&other.0.index)
    }
}

impl PartialOrd for MaterialSymbol {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Hash for MaterialSymbol {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.index.hash(state);
    }
}

/// Writes the name of the constant, such as `ArrowBack`.
impl fmt::Debug for MaterialSymbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for word in self.0.name.split('_') {
            let mut letters = word.chars();
            if let Some(first) = letters.next() {
                write!(f, "{}{}", first.to_ascii_uppercase(), letters.as_str())?;
            }
        }
        Ok(())
    }
}

/// Number of built-in Material Symbols icons.
pub const COUNT: usize = data::COUNT;

/// Numeric SVG `viewBox` (`[min_x, min_y, width, height]`) for all built-in Material Symbols.
pub const VIEW_BOX: [f32; 4] = [0., -960., 960., 960.];

/// String SVG `viewBox` attribute value for all built-in Material Symbols.
pub const VIEW_BOX_STR: &str = "0 -960 960 960";

/// Sorted Material Symbols snake_case names, indexed by [`MaterialSymbol::index`].
pub const NAMES: [&str; COUNT] = data::NAMES;

/// Outlined SVG path strings, indexed by [`MaterialSymbol::index`].
pub const OUTLINED: [&str; COUNT] = data::OUTLINED;

/// Filled SVG path strings (`None` when identical to [`OUTLINED`]), indexed by [`MaterialSymbol::index`].
pub const FILLED: [Option<&str>; COUNT] = data::FILLED;

impl MaterialSymbol {
    /// Every built-in symbol, in the sorted order of its name.
    pub const ALL: [Self; COUNT] = data::ALL;

    /// The place of the symbol in [`ALL`](Self::ALL) and in the tables of this
    /// module.
    pub const fn index(self) -> usize {
        self.0.index as usize
    }

    /// The Material Symbols snake_case name, such as `arrow_back`.
    pub const fn name(self) -> &'static str {
        self.0.name
    }

    /// Look up a symbol by its exact Material Symbols name, such as `arrow_back`.
    pub fn from_name(name: &str) -> Option<Self> {
        let index = data::NAMES.binary_search(&name).ok()?;
        Some(Self::ALL[index])
    }

    /// The Outlined SVG path data (`d` attribute) in [`VIEW_BOX`].
    pub const fn outlined_path(self) -> &'static str {
        self.0.outlined
    }

    /// The distinct Filled SVG path data (`d` attribute), or `None` when the
    /// filled form is identical to the outlined form.
    pub const fn filled_path(self) -> Option<&'static str> {
        self.0.filled
    }

    /// The Filled SVG path data when a distinct filled glyph exists, otherwise
    /// the Outlined path data.
    pub const fn filled_or_outlined_path(self) -> &'static str {
        match self.0.filled {
            Some(path) => path,
            None => self.0.outlined,
        }
    }

    /// Whether the symbol has a direction, so that it mirrors in right-to-left.
    /// The list is in `docs/md3-ux-contract.md`, "Mirrored symbols".
    pub const fn mirrors_in_rtl(self) -> bool {
        self.0.mirrors_in_rtl
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_sorted_and_round_trip() {
        assert_eq!(COUNT, 109);
        assert!(NAMES.windows(2).all(|pair| pair[0] < pair[1]));
        for (index, symbol) in MaterialSymbol::ALL.into_iter().enumerate() {
            assert_eq!(symbol.index(), index);
            assert_eq!(MaterialSymbol::from_name(symbol.name()), Some(symbol));
            assert!(!symbol.outlined_path().is_empty());
            assert!(!symbol.filled_or_outlined_path().is_empty());
        }
        assert_eq!(MaterialSymbol::Search.name(), "search");
        assert_eq!(MaterialSymbol::ArrowBack.name(), "arrow_back");
        assert_eq!(MaterialSymbol::from_name("Search"), None);
        assert!(MaterialSymbol::Favorite.filled_path().is_some());
        assert!(MaterialSymbol::Close.filled_path().is_none());
        assert_eq!(
            MaterialSymbol::Close.filled_or_outlined_path(),
            MaterialSymbol::Close.outlined_path()
        );
    }
}
