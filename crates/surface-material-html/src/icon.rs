//! Inline SVG icon nodes backed by `surface_material_tokens::MaterialSymbol`
//! or caller-supplied SVG paths.

use std::borrow::Cow;

use surface_material_tokens::symbols::{MaterialSymbol, VIEW_BOX_STR};

use crate::host::Host;
use crate::node::{Element, Node};

/// Source of an inline Material icon's SVG path data (`0 -960 960 960` viewBox).
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum IconSource {
    /// Built-in Material Symbols Outlined glyph.
    Symbol(MaterialSymbol),
    /// Built-in Material Symbols Filled glyph (falls back to outlined when identical).
    SymbolFilled(MaterialSymbol),
    /// Caller-supplied SVG `<path d="...">` string in the `0 -960 960 960` viewBox.
    Path(Cow<'static, str>),
}

impl IconSource {
    /// Create a custom icon from raw SVG path `d` commands.
    pub fn custom_path(path: impl Into<Cow<'static, str>>) -> Self {
        Self::Path(path.into())
    }

    /// Resolve the SVG path `d` string for this icon.
    pub fn path(&self) -> &str {
        match self {
            Self::Symbol(sym) => sym.outlined_path(),
            Self::SymbolFilled(sym) => sym.filled_or_outlined_path(),
            Self::Path(path) => path.as_ref(),
        }
    }

    fn path_cow(&self) -> Cow<'static, str> {
        match self {
            Self::Symbol(sym) => Cow::Borrowed(sym.outlined_path()),
            Self::SymbolFilled(sym) => Cow::Borrowed(sym.filled_or_outlined_path()),
            Self::Path(path) => path.clone(),
        }
    }
}

impl From<MaterialSymbol> for IconSource {
    fn from(symbol: MaterialSymbol) -> Self {
        Self::Symbol(symbol)
    }
}

/// Whether a symbol has a direction, so that it mirrors in right-to-left. The
/// list is in `docs/md3-ux-contract.md`, "Mirrored symbols".
fn mirrors(source: &IconSource) -> bool {
    use MaterialSymbol as S;
    matches!(
        source,
        IconSource::Symbol(symbol) | IconSource::SymbolFilled(symbol)
            if matches!(
                symbol,
                S::ArrowBack
                    | S::ArrowForward
                    | S::ChevronLeft
                    | S::ChevronRight
                    | S::Send
                    | S::Undo
                    | S::Redo
                    | S::OpenInNew
                    | S::List
                    | S::Sort
                    | S::Label
            )
    )
}

/// Build an inline decorative `<svg>` [`Element`] for an [`IconSource`].
///
/// Emits `viewBox="0 -960 960 960" fill="currentColor" aria-hidden="true" focusable="false"`.
/// A symbol with a direction also gets the class `sm-icon--mirror`.
pub fn icon_element<H: Host>(source: &IconSource, class: Option<&'static str>) -> Element<H> {
    let mut svg = Element::new("svg");
    // `base.css` flips this class in right-to-left.
    match (class, mirrors(source)) {
        (None, false) => {}
        (Some(class), false) => svg.push_attr("class", class),
        (None, true) => svg.push_attr("class", "sm-icon--mirror"),
        (Some(class), true) => svg.push_attr("class", format!("{class} sm-icon--mirror")),
    }
    svg.push_attr("viewBox", VIEW_BOX_STR);
    svg.push_attr("fill", "currentColor");
    svg.push_flag("aria-hidden", true);
    svg.push_attr("focusable", "false");
    svg.push_child(
        Element::new("path")
            .attr("d", source.path_cow())
            .into_node(),
    );
    svg
}

/// Build an inline decorative `<svg>` [`Node`] for an [`IconSource`].
pub fn icon_node<H: Host>(source: &IconSource, class: Option<&'static str>) -> Node<H> {
    icon_element(source, class).into_node()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{render_node, Plain};

    fn marked(source: IconSource, class: Option<&'static str>) -> String {
        render_node(&icon_node::<Plain>(&source, class))
    }

    /// The list of `docs/md3-ux-contract.md`, "Mirrored symbols".
    #[test]
    fn only_the_listed_symbols_get_the_mirror_class() {
        let listed: Vec<&str> = MaterialSymbol::ALL
            .into_iter()
            .filter(|&symbol| marked(symbol.into(), None).contains("class=\"sm-icon--mirror\""))
            .map(MaterialSymbol::name)
            .collect();
        assert_eq!(
            listed,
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

    #[test]
    fn the_mirror_class_joins_a_class_and_skips_custom_paths() {
        let filled = IconSource::SymbolFilled(MaterialSymbol::Label);
        assert!(marked(filled, Some("sm-x")).contains("class=\"sm-x sm-icon--mirror\""));
        let custom = IconSource::custom_path(MaterialSymbol::ArrowBack.outlined_path());
        assert!(!marked(custom, None).contains("class="));
    }
}
