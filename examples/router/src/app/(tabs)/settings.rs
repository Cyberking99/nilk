//! `/settings`: a plain function works as a page too.

use nilk::prelude::*;

use crate::app::layout_::use_notes;

pub fn Page() -> Widget {
    let notes = use_notes();
    ui! {
        Padding(padding: EdgeInsets::all(16), child: Column(spacing: 12, children: [
            Text("{notes.with(|n| n.len())} notes"),
            Link(href: "/", child: Text("Back to the notes")),
        ]))
    }
}
