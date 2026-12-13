use nilk::prelude::*;

#[derive(Clone)]
pub struct Theme(pub &'static str);

// Wraps the whole Router: a place for providers.
#[component]
pub fn Layout(children: Widget) -> Widget {
    provide_context(Theme("dark"));
    ui! {
        Column(children: [
            Text("App frame"),
            Expanded(child: { children.clone() }),
        ])
    }
}
