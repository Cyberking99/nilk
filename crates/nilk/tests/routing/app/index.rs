use nilk::prelude::*;

#[component]
pub fn Page() -> Widget {
    ui! {
        Column(children: [
            Text("Home"),
            Link(href: "/notes/3", child: Text("note 3")),
            Link(to: { crate::Route::Settings }, child: Text("settings")),
            Link(href: "/users/ada lovelace", child: Text("ada")),
        ])
    }
}
