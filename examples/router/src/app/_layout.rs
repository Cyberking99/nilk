//! Wraps the whole router: the notes live here, so every page shares them.

use nilk::prelude::*;

/// The notes, shared by every page.
#[derive(Clone, Copy)]
pub struct Notes(pub Signal<Vec<String>>);

pub fn use_notes() -> Signal<Vec<String>> {
    use_context::<Notes>().expect("the root layout provides the notes").0
}

#[component]
pub fn Layout(children: Widget) -> Widget {
    let notes = use_signal(|| vec!["Groceries".to_string(), "Ideas".to_string()]);
    provide_context(Notes(notes));
    children.clone()
}
