//! The notes app on the mock backend: results, the modal, the discard
//! prompt, tabs, the deep link and the saved stack.

use nilk::{EventKind, PropValue};
use nilk_notes::App;
use nilk_test::TestApp;

/// Taps the note titled `title` (its row's `GestureDetector`).
fn open_note(app: &mut TestApp, title: &str) {
    let mut node = app.text_node(title);
    while !app.backend.listens(node, EventKind::Tap) {
        node = app.backend.parent(node).expect("a tappable row");
    }
    app.tap(node, 1.0, 1.0);
}

fn enabled(app: &TestApp, label: &str) -> bool {
    app.backend.prop(app.button(label), "enabled") != Some(&PropValue::Bool(false))
}

#[test]
fn writes_a_new_note_in_a_modal() {
    let mut app = TestApp::new(App::new());
    assert!(app.shape().contains("1 notes"), "{}", app.shape());
    app.press_button("New");
    assert!(
        app.shape().contains("Screen \"New note\" header modal"),
        "{}",
        app.shape()
    );
    assert!(!enabled(&app, "Save"));
    let title = app.field(0);
    app.type_text(title, "Groceries");
    let body = app.field(1);
    app.type_text(body, "milk\neggs");
    app.press_button("Save");
    app.settle();
    let shape = app.shape();
    assert!(shape.contains("2 notes"), "{shape}");
    assert!(shape.contains("Groceries"), "{shape}");
    assert!(shape.contains("Text \"milk\""), "{shape}");
    assert!(shape.contains("Note saved."), "{shape}");
}

#[test]
fn edits_a_note_and_back_asks_first() {
    let mut app = TestApp::new(App::new());
    open_note(&mut app, "Welcome");
    assert!(
        app.shape().contains("Screen \"Edit note\" header\n"),
        "{}",
        app.shape()
    );
    let title = app.field(0);
    app.type_text(title, "Hello");

    // Back (the header's or the system's) asks before dropping the edit...
    assert!(app.back());
    assert!(
        app.shape().contains("Discard your changes?"),
        "{}",
        app.shape()
    );
    app.press_button("Keep editing");
    assert!(!app.shape().contains("Discard your changes?"));
    // ...and Discard leaves without saving or a result.
    assert!(app.back());
    app.press_button("Discard");
    app.settle();
    let shape = app.shape();
    assert!(shape.contains("Welcome"), "{shape}");
    assert!(!shape.contains("Hello"), "{shape}");
    assert!(!shape.contains("Note saved."), "{shape}");
}

#[test]
fn back_while_asking_discards() {
    let mut app = TestApp::new(App::new());
    open_note(&mut app, "Welcome");
    let title = app.field(0);
    app.type_text(title, "Hello");
    assert!(app.back());
    assert!(app.back());
    assert!(app.shape().contains("1 notes"), "{}", app.shape());
    assert!(!app.shape().contains("Hello"), "{}", app.shape());
}

#[test]
fn saving_an_edit_confirms_it() {
    let mut app = TestApp::new(App::new());
    open_note(&mut app, "Welcome");
    let title = app.field(0);
    app.type_text(title, "Hello");
    app.press_button("Save");
    app.settle();
    let shape = app.shape();
    assert!(shape.contains("Text \"Hello\""), "{shape}");
    assert!(shape.contains("Note saved."), "{shape}");
}

#[test]
fn unchanged_notes_go_straight_back() {
    let mut app = TestApp::new(App::new());
    open_note(&mut app, "Welcome");
    assert!(app.back());
    assert!(app.shape().contains("1 notes"), "{}", app.shape());
    // On the list, back leaves the app.
    assert!(!app.back());
}

#[test]
fn deletes_a_note() {
    let mut app = TestApp::new(App::new());
    open_note(&mut app, "Welcome");
    app.press_button("Delete");
    app.settle();
    let shape = app.shape();
    assert!(shape.contains("0 notes"), "{shape}");
    assert!(shape.contains("Note deleted."), "{shape}");
}

#[test]
fn the_about_tab() {
    let mut app = TestApp::new(App::new());
    app.select_tab(0, 1);
    let shape = app.shape();
    assert!(shape.contains("Screen \"Notes\" hidden"), "{shape}");
    assert!(
        shape.contains("notes://edit/1 opens the first note."),
        "{shape}"
    );
}

#[test]
fn a_link_opens_its_note() {
    let mut app = TestApp::opened_with(App::new(), "notes://edit/1");
    let shape = app.shape();
    assert!(shape.contains("Screen \"Edit note\" header\n"), "{shape}");
    assert!(shape.contains("TextField \"Welcome\""), "{shape}");
    assert!(app.back());
    assert!(app.shape().contains("1 notes"), "{}", app.shape());
}

#[test]
fn a_link_to_a_missing_note_writes_a_new_one() {
    let mut app = TestApp::opened_with(App::new(), "notes://edit/9");
    let shape = app.shape();
    assert!(shape.contains("Screen \"New note\" header\n"), "{shape}");
    assert!(!shape.contains("Delete"), "{shape}");
    let title = app.field(0);
    app.type_text(title, "Found");
    app.press_button("Save");
    assert!(app.shape().contains("2 notes"), "{}", app.shape());
}

#[test]
fn the_open_note_comes_back_after_process_death() {
    let saved = {
        let mut app = TestApp::new(App::new());
        open_note(&mut app, "Welcome");
        app.save_state()
    };
    let mut app = TestApp::restored(App::new(), &saved);
    assert!(
        app.shape().contains("Screen \"Edit note\" header\n"),
        "{}",
        app.shape()
    );
    assert!(app.back());
    assert!(app.shape().contains("1 notes"), "{}", app.shape());
}
