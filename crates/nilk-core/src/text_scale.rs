//! The system's text size setting (Android *Font size*, iOS *Dynamic
//! Type*).

use std::cell::Cell;

use crate::reactive::Signal;

// clippy 1.100 flags `const` initializers here anyway.
thread_local! {
    #[allow(clippy::missing_const_for_thread_local)]
    static TEXT_SCALE: Cell<Option<Signal<f32>>> = const { Cell::new(None) };
}

pub(crate) fn set_signal(signal: Option<Signal<f32>>) {
    TEXT_SCALE.with(|s| s.set(signal));
}

/// Sets the text scale (from `VirtualDom::set_text_scale`). Returns
/// whether it changed. A scale that isn't a positive number is taken as
/// 1.0.
pub(crate) fn set(scale: f32) -> bool {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        log::warn!("text scale {scale} is not a positive number; using 1.0");
        1.0
    };
    let Some(signal) = TEXT_SCALE.with(Cell::get) else {
        return false;
    };
    if signal.peek() == scale {
        return false;
    }
    log::debug!("text scale: {scale}");
    signal.set(scale);
    true
}

/// The system's text size multiplier: 1.0 by default, 2.0 when the user
/// asks for text twice as large. Text already scales by it: a 16 px font
/// size is drawn and measured at 32 px at 2.0. Read it to adapt layouts,
/// for example to stack a row's items vertically when text is large.
///
/// Reading it subscribes the component, which re-renders when the setting
/// changes. Like [`use_window`](crate::use_window), it may be called
/// anywhere, including conditionally and in effects.
///
/// On Android 14 and later the system grows large text less than this
/// (nonlinear font scaling): it is the setting, not an exact ratio.
pub fn use_text_scale() -> f32 {
    TEXT_SCALE.with(Cell::get).map_or(1.0, |s| s.get())
}
