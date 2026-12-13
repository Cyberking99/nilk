use nilk::prelude::*;

#[component]
pub fn Page(id: u32) -> Widget {
    ui! {
        Column(children: [
            Text("Note {id}"),
            Link(href: "/settings", child: Text("back to settings")),
        ])
    }
}
