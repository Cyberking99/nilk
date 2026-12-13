//! A tabs layout: the pages beside it are tabs, in this order.

use nilk::prelude::*;

pub fn tabs() -> TabLayout {
    TabLayout::new()
        .tab("index", Tab::new().title("Notes"))
        .tab("settings", Tab::new().title("Settings"))
}
