//! The six controls of the Button page. One value drives both versions.

use surface_material::{ButtonAppearance, ButtonShape, ButtonSize, Density};

pub const VARIANTS: [(ButtonAppearance, &str, &str); 5] = [
    (ButtonAppearance::Elevated, "elevated", "Elevated"),
    (ButtonAppearance::Filled, "filled", "Filled"),
    (ButtonAppearance::Tonal, "tonal", "Tonal"),
    (ButtonAppearance::Outlined, "outlined", "Outlined"),
    (ButtonAppearance::Text, "text", "Text"),
];
pub const SIZES: [(ButtonSize, &str, &str); 5] = [
    (ButtonSize::ExtraSmall, "extra-small", "Extra small"),
    (ButtonSize::Small, "small", "Small"),
    (ButtonSize::Medium, "medium", "Medium"),
    (ButtonSize::Large, "large", "Large"),
    (ButtonSize::ExtraLarge, "extra-large", "Extra large"),
];
pub const SHAPES: [(ButtonShape, &str, &str); 2] = [
    (ButtonShape::Round, "round", "Round"),
    (ButtonShape::Square, "square", "Square"),
];
/// Level, and the name of the `Density` variant.
pub const DENSITIES: [(Density, &str, &str); 4] = [
    (Density::Standard, "0", "Standard"),
    (Density::Comfortable, "-1", "Comfortable"),
    (Density::Compact, "-2", "Compact"),
    (Density::Dense, "-3", "Dense"),
];

/// Indexes into the tables above, plus the two switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Controls {
    pub variant: usize,
    pub size: usize,
    pub shape: usize,
    pub density: usize,
    pub dark: bool,
    pub disabled: bool,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            variant: 1,
            size: 1,
            shape: 0,
            density: 0,
            dark: false,
            disabled: false,
        }
    }
}

impl Controls {
    /// Every combination of the six controls.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..800).map(|n| Self {
            variant: n / 160,
            size: n / 32 % 5,
            shape: n / 16 % 2,
            density: n / 4 % 4,
            dark: n / 2 % 2 == 1,
            disabled: n % 2 == 1,
        })
    }

    /// The key of the HTML preview. Density and theme are not part of it.
    pub fn preview_key(&self) -> String {
        format!(
            "{}|{}|{}|{}",
            VARIANTS[self.variant].1,
            SIZES[self.size].1,
            SHAPES[self.shape].1,
            u8::from(self.disabled)
        )
    }

    /// The key of the code of one combination.
    pub fn key(&self) -> String {
        format!(
            "{}|{}|{}",
            self.preview_key(),
            DENSITIES[self.density].1,
            if self.dark { "dark" } else { "light" }
        )
    }
}
