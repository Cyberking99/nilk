use nilk::prelude::*;

#[component]
pub fn Page() -> Widget {
    ui! {
        Column(children: [
            Text("Home page"),
            Link(href: "/settings", child: Text("to settings")),
            Link(href: "/notes/3", child: Text("note 3")),
        ])
    }
}
