//! File-based routing with a tabs layout: `tests/routing_tabs/app`.

use nilk::{NodeKind, PropValue};
use nilk_test::TestApp;

nilk::routes!("tests/routing_tabs/app");

fn tap_link(app: &mut TestApp, label: &str) {
    let text = app.text_node(label);
    let link = app.backend.parent(text).expect("the link's view");
    app.tap(link, 1.0, 1.0);
}

fn selected_tab(app: &TestApp) -> Option<PropValue> {
    let tabs = app.nth(NodeKind::Tabs, 0);
    app.backend.prop(tabs, "selected").cloned()
}

#[test]
fn tabs_follow_the_layout_then_the_rest() {
    let app = TestApp::new(Router::new());
    let tree = app.tree();
    assert!(tree.contains("Home page"), "{tree}");
    let tabs = app.nth(NodeKind::Tabs, 0);
    let titles: Vec<_> = app
        .backend
        .children(tabs)
        .iter()
        .map(|&t| app.backend.prop(t, "tab_title").cloned())
        .collect();
    assert_eq!(
        titles,
        [
            Some(PropValue::Str("Home".into())),
            Some(PropValue::Str("Settings".into())),
            Some(PropValue::Str("inbox".into())),
        ]
    );
}

#[test]
fn a_link_to_a_tab_selects_it() {
    let mut app = TestApp::new(Router::new());
    tap_link(&mut app, "to settings");
    assert_eq!(selected_tab(&app), Some(PropValue::Int(1)));
    assert!(app.tree().contains("Settings page"), "{}", app.tree());
    // Nothing was pushed.
    assert!(!app.back());
}

#[test]
fn other_pages_open_over_the_tabs() {
    let mut app = TestApp::new(Router::new());
    tap_link(&mut app, "note 3");
    let tree = app.tree();
    assert!(
        tree.contains("Note 3") && !tree.contains("Home page"),
        "{tree}"
    );
    // A link to a tab from there goes back to the tabs.
    tap_link(&mut app, "back to settings");
    assert!(app.tree().contains("Settings page"), "{}", app.tree());
    assert_eq!(selected_tab(&app), Some(PropValue::Int(1)));
    assert!(!app.back());
}

#[test]
fn a_deep_link_to_a_tab_opens_it() {
    let app = TestApp::opened_with(Router::new(), "myapp://inbox");
    assert!(app.tree().contains("Inbox page"), "{}", app.tree());
    assert_eq!(selected_tab(&app), Some(PropValue::Int(2)));
}

#[test]
fn a_deep_link_over_the_tabs_keeps_one_tabs_screen() {
    assert_eq!(
        Route::NotesId { id: 3 }.stack(),
        [Route::Index, Route::NotesId { id: 3 }]
    );
    let mut app = TestApp::opened_with(Router::new(), "myapp://notes/3");
    assert!(app.tree().contains("Note 3"), "{}", app.tree());
    assert!(app.back());
    assert!(app.tree().contains("Home page"), "{}", app.tree());
    assert!(!app.back());
}
