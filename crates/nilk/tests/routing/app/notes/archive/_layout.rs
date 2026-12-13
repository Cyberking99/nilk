use nilk::prelude::*;

pub fn Layout(children: Widget) -> Widget {
    ui! { Column(children: [Text("Archive"), { children }]) }
}
