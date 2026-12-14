//! File-based routing: every file in `src/app` is a page.
//!
//! ```text
//! src/app/_layout.rs           provides the notes to every page
//! src/app/(tabs)/_layout.rs    the tab bar: Home and Settings
//! src/app/(tabs)/index.rs      /
//! src/app/(tabs)/settings.rs   /settings
//! src/app/notes/_layout.rs     pads every note page
//! src/app/notes/new.rs         /notes/new
//! src/app/notes/[id].rs        /notes/0, /notes/1, ...
//! ```
//!
//! Deep links: `nilkrouter://notes/1` opens the tabs, then note 1.
//! `theme` picks light or dark colours from the system's mode.

use nilk::prelude::*;

pub mod theme;

nilk::routes!();

#[component]
pub fn App() -> Widget {
    ui! { Router(header: true) }
}

#[cfg(target_os = "android")]
nilk_android::export_app!(App);

#[cfg(target_os = "ios")]
nilk_ios::export_app!(App);
