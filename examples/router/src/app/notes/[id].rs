//! `/notes/0`, `/notes/1`, ...: `id` is parsed from the href.

use nilk::prelude::*;

use crate::app::layout_::use_notes;

#[component]
pub fn Page(id: usize) -> Widget {
    let notes = use_notes();
    let title = notes.with(|n| n.get(id).cloned());
    use_screen_options(ScreenOptions::new().title(format!("Note {id}")));
    ui! {
        Column(spacing: 12, children: [
            Text(title.unwrap_or_else(|| "No such note".into())),
            // A tab from over the tabs: goes back to them and selects it.
            Link(href: "/settings", child: Text("Settings")),
        ])
    }
}
