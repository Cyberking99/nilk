//! Runtime support for `routes!` (file-based routing): tab layouts.

use std::cell::RefCell;
use std::rc::Rc;

use crate::navigation::{Tab, Tabs, TabsHandle, use_tabs};
use crate::widget::{Widget, component_fn};

/// The tab bar of a tabs layout: a `_layout.rs` with `fn tabs()`.
///
/// ```ignore
/// // src/app/(tabs)/_layout.rs
/// pub fn tabs() -> TabLayout {
///     TabLayout::new()
///         .tab("index", Tab::new().title("Home").icon("icons/home.png"))
///         .tab("settings", Tab::new().title("Settings").icon("icons/gear.png"))
/// }
/// ```
///
/// Each `tab` names a page file in the layout's folder, without `.rs`, and
/// gives its title and icons. The tabs show in this order. Pages in the
/// folder that aren't named come after them, titled with their names. A
/// name given as a string literal with no page beside the layout is a
/// build error; other names are checked when the tabs show.
pub struct TabLayout {
    tabs: Vec<(String, Tab)>,
}

impl TabLayout {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        TabLayout { tabs: Vec::new() }
    }

    /// The tab for page `name` (`index` for `index.rs`). Its `child` is the
    /// page; one set here is ignored.
    pub fn tab(mut self, name: impl Into<String>, tab: Tab) -> Self {
        self.tabs.push((name.into(), tab));
        self
    }
}

/// A page of a tabs layout: its name and how to make it.
#[doc(hidden)]
pub type TabPage = (&'static str, Rc<dyn Fn() -> Widget>);

/// The shown tabs of one tabs layout, so that a link to one of its pages
/// can select it.
#[doc(hidden)]
#[derive(Clone, Default)]
pub struct TabRegistry(Rc<RefCell<Option<ShownTabs>>>);

/// The shown tabs, and their pages' names in order.
type ShownTabs = (TabsHandle, Vec<&'static str>);

impl TabRegistry {
    /// Selects the tab for page `name`; `false` if the tabs aren't shown.
    pub fn select(&self, name: &str) -> bool {
        let Some((tabs, order)) = &*self.0.borrow() else {
            return false;
        };
        match order.iter().position(|n| *n == name) {
            Some(i) => {
                tabs.select(i);
                true
            }
            None => false,
        }
    }
}

/// The screen of a tabs layout: `pages` as tabs in `layout`'s order,
/// showing `initial`.
#[doc(hidden)]
pub fn tab_screen(
    layout: TabLayout,
    pages: Vec<TabPage>,
    initial: &'static str,
    registry: TabRegistry,
) -> Widget {
    let mut order: Vec<(&'static str, Tab)> = Vec::new();
    for (name, tab) in layout.tabs {
        match pages.iter().find(|(n, _)| *n == name) {
            Some((n, _)) if !order.iter().any(|(o, _)| o == n) => order.push((n, tab)),
            Some(_) => log::warn!("TabLayout: the tab `{name}` is given twice"),
            None => log::warn!("TabLayout: no page `{name}.rs` beside the layout"),
        }
    }
    for (name, _) in &pages {
        if !order.iter().any(|(n, _)| n == name) {
            order.push((name, Tab::new().title(*name)));
        }
    }
    let names: Vec<&'static str> = order.iter().map(|(n, _)| *n).collect();
    let selected = names.iter().position(|n| *n == initial).unwrap_or(0);
    let tabs = order.into_iter().map(|(name, tab)| {
        let page = pages
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, make)| make.clone())
            .expect("every tab is a page");
        let registry = registry.clone();
        let names = names.clone();
        tab.child(component_fn(move || {
            *registry.0.borrow_mut() = Some((use_tabs(), names.clone()));
            page()
        }))
    });
    Tabs::new().initial(selected).children(tabs).into()
}
