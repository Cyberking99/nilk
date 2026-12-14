//! The router example against the mock backend.

use nilk::{NodeKind, PropValue};
use nilk_router::{App, Route};
use nilk_test::{MockPlatform, TestApp};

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
fn the_files_are_the_routes() {
    assert_eq!(Route::from_href("/"), Some(Route::Index));
    assert_eq!(Route::from_href("/settings"), Some(Route::Settings));
    assert_eq!(Route::from_href("/notes/new"), Some(Route::NotesNew));
    assert_eq!(Route::from_href("/notes/4"), Some(Route::NotesId { id: 4 }));
    assert_eq!(Route::from_href("/notes/four"), None);
}

#[test]
fn a_note_opens_over_the_tabs() {
    let mut app = TestApp::new(App::new());
    tap_link(&mut app, "Ideas");
    assert!(app.tree().contains("Ideas"), "{}", app.tree());
    assert!(!app.tree().contains("New note"), "{}", app.tree());
    assert!(app.back());
    assert!(app.tree().contains("New note"), "{}", app.tree());
}

#[test]
fn a_new_note_is_added_and_shown() {
    let mut app = TestApp::new(App::new());
    app.press_button("New note");
    app.press_button("Add");
    assert!(app.tree().contains("Note 3"), "{}", app.tree());
    // Replaced: back goes to the list, which shows the new note.
    assert!(app.back());
    assert!(app.tree().contains("Note 3"), "{}", app.tree());
    assert!(!app.back());
}

#[test]
fn a_new_note_takes_its_title() {
    let mut app = TestApp::new(App::new());
    app.press_button("New note");
    let field = app.field(0);
    app.type_text(field, "Milk");
    app.press_button("Add");
    assert!(app.tree().contains("Milk"), "{}", app.tree());
}

#[test]
fn the_add_button_stays_above_the_keyboard() {
    let mut app = TestApp::new(App::new());
    app.press_button("New note");
    let add = app.button("Add");
    let window = app.frame(app.nth(NodeKind::Screen, 0));
    app.show_keyboard(300.0);
    let f = app.frame(add);
    assert!(
        f.y + f.height <= window.height - 300.0,
        "{f:?}\n{}",
        app.tree()
    );
}

#[test]
fn links_to_the_settings_tab_select_it() {
    let mut app = TestApp::new(App::new());
    tap_link(&mut app, "Open settings");
    assert_eq!(selected_tab(&app), Some(PropValue::Int(1)));
    assert!(app.tree().contains("2 notes"), "{}", app.tree());
    // And from a note over the tabs.
    tap_link(&mut app, "Back to the notes");
    tap_link(&mut app, "Groceries");
    tap_link(&mut app, "Settings");
    assert_eq!(selected_tab(&app), Some(PropValue::Int(1)));
    assert!(!app.back());
}

#[test]
fn a_deep_link_opens_the_tabs_then_the_note() {
    let mut app = TestApp::opened_with(App::new(), "nilkrouter://notes/1");
    assert!(app.tree().contains("Ideas"), "{}", app.tree());
    assert!(app.back());
    assert!(app.tree().contains("Groceries"), "{}", app.tree());
}

#[test]
fn a_website_opens_in_the_browser() {
    let native = MockPlatform::install();
    native.on("nilk.url_launcher", "launch", |_: String| Ok(true));
    let mut app = TestApp::new(App::new());
    tap_link(&mut app, "nilk.dev");
    app.settle();
    assert_eq!(
        native.args::<String>("nilk.url_launcher", "launch"),
        ["https://nilk.dev"]
    );
}

#[test]
fn settings_follow_the_system_mode() {
    use nilk::{ColorScheme, StyleProp};
    use nilk_router::theme::{DARK, LIGHT};
    let mut app = TestApp::opened_with(App::new(), "nilkrouter://settings");
    assert!(app.tree().contains("Appearance: light"), "{}", app.tree());
    assert!(
        app.backend
            .find_styled(&StyleProp::Background(LIGHT.card))
            .is_some()
    );
    app.set_color_scheme(ColorScheme::Dark);
    assert!(app.tree().contains("Appearance: dark"), "{}", app.tree());
    assert!(
        app.backend
            .find_styled(&StyleProp::Background(DARK.card))
            .is_some()
    );
    assert!(
        app.backend
            .find_styled(&StyleProp::Background(LIGHT.card))
            .is_none()
    );
}

#[test]
fn settings_show_the_system_text_size() {
    let mut app = TestApp::opened_with(App::new(), "nilkrouter://settings");
    assert!(app.tree().contains("Text size: 100%"), "{}", app.tree());
    app.set_text_scale(1.3);
    assert!(app.tree().contains("Text size: 130%"), "{}", app.tree());
}
