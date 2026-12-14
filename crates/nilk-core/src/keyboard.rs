//! The soft keyboard: how much of the window it covers.

use std::cell::Cell;

use crate::reactive::Signal;

// clippy 1.100 flags `const` initializers here anyway.
thread_local! {
    #[allow(clippy::missing_const_for_thread_local)]
    static KEYBOARD: Cell<Option<Signal<f32>>> = const { Cell::new(None) };
}

pub(crate) fn set_signal(signal: Option<Signal<f32>>) {
    KEYBOARD.with(|s| s.set(signal));
}

/// Sets the keyboard inset (from `VirtualDom::set_keyboard_inset`).
/// Returns whether it changed. An inset that isn't a positive number is
/// taken as 0 (hidden).
pub(crate) fn set(inset: f32) -> bool {
    let inset = if inset.is_finite() && inset > 0.0 {
        inset
    } else {
        0.0
    };
    let Some(signal) = KEYBOARD.with(Cell::get) else {
        return false;
    };
    if signal.peek() == inset {
        return false;
    }
    log::debug!("keyboard inset: {inset}");
    signal.set(inset);
    true
}

/// How much of the window the soft keyboard covers, in logical pixels
/// from the window's bottom edge: 0 while it's hidden.
///
/// Screens already keep their content above the keyboard (see
/// [`ScreenOptions::avoid_keyboard`](crate::ScreenOptions::avoid_keyboard)),
/// and [`KeyboardAvoidingView`](crate::KeyboardAvoidingView) does it
/// outside a navigator. Read this for anything else, like moving a
/// floating button.
///
/// Reading it subscribes the component, which re-renders when the
/// keyboard opens, closes or changes height. Like
/// [`use_window`](crate::use_window), it may be called anywhere,
/// including conditionally and in effects.
pub fn use_keyboard_inset() -> f32 {
    KEYBOARD.with(Cell::get).map_or(0.0, |s| s.get())
}
