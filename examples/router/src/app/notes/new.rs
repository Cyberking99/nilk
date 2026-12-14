//! `/notes/new`: a fixed name, so it wins over `[id].rs`.

use nilk::prelude::*;

use crate::Route;
use crate::app::layout_::use_notes;

#[component]
pub fn Page() -> Widget {
    use_screen_options(ScreenOptions::new().title("New note"));
    let notes = use_notes();
    let nav = use_navigator::<Route>();
    let title = use_signal(String::new);
    // The screen keeps its content above the keyboard: the Add button
    // stays in view while you type.
    ui! {
        Padding(padding: EdgeInsets::all(16), child: Column(spacing: 12, children: [
            TextField(
                value: title(),
                on_changed: move |s| title.set(s),
                decoration: InputDecoration::new().hint_text("Title"),
            ),
            Expanded(child: Text("Add a note to the list.")),
            Button(label: "Add", on_pressed: move |_| {
                let id = notes.with(|list| list.len());
                let name = title.with(|t| t.trim().to_string());
                let name = if name.is_empty() { format!("Note {}", id + 1) } else { name };
                notes.update(|list| list.push(name));
                nav.replace(Route::NotesId { id });
            }),
        ]))
    }
}
