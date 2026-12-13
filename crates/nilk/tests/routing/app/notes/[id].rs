use nilk::prelude::*;

#[component]
pub fn Page(id: u32) -> Widget {
    let next = id + 1;
    ui! {
        Column(children: [
            Text("Note {id}"),
            Link(href: "/notes/{next}", replace: true, child: Text("next")),
        ])
    }
}
