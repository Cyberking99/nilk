//! Tabs with icons: three tabs, each with a single-colour PNG from
//! `assets/icons/` that the tab bar tints. Home has a filled icon for while
//! it's selected; the others use the same icon in both states.

use nilk::prelude::*;

#[component]
pub fn App() -> Widget {
    ui! {
        Tabs(children: [
            Tab(
                title: "Home",
                icon: "icons/home.png",
                selected_icon: "icons/home-filled.png",
                child: Page(name: "Home"),
            ),
            Tab(title: "Search", icon: "icons/search.png", child: Page(name: "Search")),
            Tab(title: "Profile", icon: "icons/profile.png", child: Page(name: "Profile")),
        ])
    }
}

#[component]
fn Page(name: String) -> Widget {
    ui! { Center(child: Text(name)) }
}

#[cfg(target_os = "android")]
nilk_android::export_app!(App);

#[cfg(target_os = "ios")]
nilk_ios::export_app!(App);
