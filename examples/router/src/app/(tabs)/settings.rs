//! `/settings`: a plain function works as a page too.

use nilk::prelude::*;

use crate::app::layout_::use_notes;
use crate::theme::palette;

pub fn Page() -> Widget {
    let notes = use_notes();
    let mode = if use_color_scheme().is_dark() { "dark" } else { "light" };
    let p = palette();
    let text_size = (use_text_scale() * 100.0).round();
    ui! {
        Padding(padding: EdgeInsets::all(16), child: Column(spacing: 12, children: [
            Text("{notes.with(|n| n.len())} notes"),
            // Switch the system to dark mode: this card follows.
            Container(padding: EdgeInsets::all(12), color: p.card, child:
                Text("Appearance: {mode}", style: TextStyle::new().color(p.text))),
            // The system font size: text already follows it.
            Text("Text size: {text_size}%"),
            Link(href: "/", child: Text("Back to the notes")),
        ]))
    }
}
