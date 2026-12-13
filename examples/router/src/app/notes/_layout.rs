//! Wraps each page under `notes/`.

use nilk::prelude::*;

pub fn Layout(children: Widget) -> Widget {
    ui! { Padding(padding: EdgeInsets::all(16), child: { children }) }
}
