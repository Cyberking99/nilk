use nilk::prelude::*;

#[component]
pub fn Layout(children: Widget) -> Widget {
    let theme = use_context::<crate::app::layout_::Theme>().expect("the root layout's theme");
    ui! {
        Column(children: [
            Text("Account, {theme.0}"),
            { children.clone() },
        ])
    }
}
