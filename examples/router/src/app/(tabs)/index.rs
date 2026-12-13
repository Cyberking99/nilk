//! `/`: the list of notes.

use nilk::prelude::*;

use crate::app::layout_::use_notes;

#[component]
pub fn Page() -> Widget {
    use_screen_options(ScreenOptions::new().title("Notes"));
    let notes = use_notes();
    ui! {
        Padding(padding: EdgeInsets::all(16), child: Column(spacing: 12, children: [
            for (id, title) in notes().into_iter().enumerate() {
                Link(key: id, href: "/notes/{id}", child: Text(title))
            },
            // as_child: the Button keeps its look; the link navigates.
            Link(href: "/notes/new", as_child: true, child: Button(label: "New note")),
            // A tab: selects it instead of opening a screen.
            Link(href: "/settings", child: Text("Open settings")),
            // No page takes it: opens in the browser.
            Link(href: "https://nilk.dev", child: Text("nilk.dev")),
        ]))
    }
}
