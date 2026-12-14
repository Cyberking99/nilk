//! Light and dark palettes, following the system's mode.

use nilk::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub card: Color,
    pub text: Color,
}

pub const LIGHT: Palette = Palette {
    card: Color::new(0xFFF2_F2F7),
    text: Colors::BLACK,
};

pub const DARK: Palette = Palette {
    card: Color::new(0xFF2C_2C2E),
    text: Colors::WHITE,
};

/// The palette for the system's mode. Every component that calls it
/// re-renders when the user switches between light and dark.
pub fn palette() -> Palette {
    use_color_scheme().pick(LIGHT, DARK)
}
