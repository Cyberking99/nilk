use nilk::prelude::*;

pub fn Page(name: String) -> Widget {
    ui! { Text("User {name}") }
}
