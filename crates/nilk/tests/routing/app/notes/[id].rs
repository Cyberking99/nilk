use nilk::prelude::*;

#[component]
pub fn Page(id: u32) -> Widget {
    ui! {
        Column(children: [
            Text("Note {id}"),
            Link(href: "/notes/{id + 1}", replace: true, child: Text("next")),
        ])
    }
}
