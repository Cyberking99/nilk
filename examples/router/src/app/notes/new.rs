//! `/notes/new`: a fixed name, so it wins over `[id].rs`.

use nilk::prelude::*;

use crate::Route;
use crate::app::layout_::use_notes;

#[component]
pub fn Page() -> Widget {
    use_screen_options(ScreenOptions::new().title("New note"));
    let notes = use_notes();
    let nav = use_navigator::<Route>();
    ui! {
        Column(spacing: 12, children: [
            Text("Add a note to the list."),
            Button(label: "Add", on_pressed: move |_| {
                let id = notes.with(|list| list.len());
                notes.update(|list| list.push(format!("Note {}", id + 1)));
                nav.replace(Route::NotesId { id });
            }),
        ])
    }
}
