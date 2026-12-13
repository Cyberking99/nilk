use nilk::prelude::*;

pub fn tabs() -> TabLayout {
    TabLayout::new()
        .tab("index", Tab::new().title("Home"))
        .tab("settings", Tab::new().title("Settings"))
}
