use nilk::prelude::*;

// Wraps every page under notes/. A plain function works too.
pub fn Layout(children: Widget) -> Widget {
    ui! {
        Column(children: [
            Text("Notes section"),
            { children },
        ])
    }
}
