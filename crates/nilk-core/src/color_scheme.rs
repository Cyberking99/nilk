//! The system's light or dark mode.

use std::cell::Cell;

use crate::reactive::Signal;

/// Whether the system shows light or dark UI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ColorScheme {
    /// Dark content on a light background. The default, until the
    /// platform reports otherwise.
    #[default]
    Light,
    /// Light content on a dark background.
    Dark,
}

impl ColorScheme {
    /// Whether this is [`ColorScheme::Dark`].
    pub fn is_dark(self) -> bool {
        self == ColorScheme::Dark
    }

    /// `light` in light mode, `dark` in dark mode:
    /// `use_color_scheme().pick(Colors::WHITE, Colors::BLACK)`.
    pub fn pick<T>(self, light: T, dark: T) -> T {
        match self {
            ColorScheme::Light => light,
            ColorScheme::Dark => dark,
        }
    }
}

// clippy 1.100 flags `const` initializers here anyway.
thread_local! {
    #[allow(clippy::missing_const_for_thread_local)]
    static COLOR_SCHEME: Cell<Option<Signal<ColorScheme>>> = const { Cell::new(None) };
}

pub(crate) fn set_signal(signal: Option<Signal<ColorScheme>>) {
    COLOR_SCHEME.with(|s| s.set(signal));
}

/// Sets the color scheme (from `VirtualDom::set_color_scheme`). Returns
/// whether it changed.
pub(crate) fn set(scheme: ColorScheme) -> bool {
    let Some(signal) = COLOR_SCHEME.with(Cell::get) else {
        return false;
    };
    if signal.peek() == scheme {
        return false;
    }
    log::debug!("color scheme: {scheme:?}");
    signal.set(scheme);
    true
}

/// Whether the system is in light or dark mode. Reading it subscribes the
/// component, which re-renders when the user switches modes. Like
/// [`use_window`](crate::use_window), it may be called anywhere, including
/// conditionally and in effects.
///
/// ```ignore
/// let scheme = use_color_scheme();
/// Text::new("Hello").style(TextStyle::new().color(scheme.pick(Colors::BLACK, Colors::WHITE)))
/// ```
pub fn use_color_scheme() -> ColorScheme {
    COLOR_SCHEME
        .with(Cell::get)
        .map(|s| s.get())
        .unwrap_or_default()
}
