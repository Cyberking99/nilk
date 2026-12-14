//! The soft keyboard: `use_keyboard_inset`, screens that keep their content
//! above it, and `KeyboardAvoidingView`.

use nilk::prelude::*;
use nilk::{EdgeInsets, WindowMetrics};
use nilk_test::{BAR_HEIGHT, TestApp, WINDOW};

const KEYBOARD: f32 = 300.0;
/// A button's height on the mock backend.
const BUTTON: f32 = 40.0;

#[derive(Clone, PartialEq, Debug)]
enum Route {
    Form,
    OwnKeyboard,
}

/// A list that fills the screen, with a send button at the bottom.
#[component]
fn Form() -> Widget {
    ui! {
        Column(children: [
            Expanded(child: Text("messages")),
            Button(label: "send", on_pressed: |_| {}),
        ])
    }
}

#[component]
fn OwnKeyboard() -> Widget {
    use_screen_options(ScreenOptions::new().avoid_keyboard(false));
    ui! { Form() }
}

fn screens(route: &Route) -> Widget {
    match route {
        Route::Form => ui! { Form() },
        Route::OwnKeyboard => ui! { OwnKeyboard() },
    }
}

#[component]
fn Stacked(initial: Route) -> Widget {
    ui! { Navigator(initial: initial.clone(), builder: screens) }
}

fn send_y(app: &TestApp) -> f32 {
    app.frame(app.button("send")).y
}

#[test]
fn a_screen_keeps_its_content_above_the_keyboard() {
    let mut app = TestApp::new(Stacked::new().initial(Route::Form));
    assert_eq!(send_y(&app), WINDOW.height - BUTTON, "{}", app.tree());
    app.show_keyboard(KEYBOARD);
    assert_eq!(
        send_y(&app),
        WINDOW.height - KEYBOARD - BUTTON,
        "{}",
        app.tree()
    );
    app.hide_keyboard();
    assert_eq!(send_y(&app), WINDOW.height - BUTTON, "{}", app.tree());
}

#[test]
fn the_content_is_not_mounted_again() {
    let mut app = TestApp::new(Stacked::new().initial(Route::Form));
    let button = app.button("send");
    app.show_keyboard(KEYBOARD);
    assert_eq!(app.button("send"), button);
}

#[test]
fn a_screen_can_opt_out() {
    let mut app = TestApp::new(Stacked::new().initial(Route::OwnKeyboard));
    app.show_keyboard(KEYBOARD);
    assert_eq!(send_y(&app), WINDOW.height - BUTTON, "{}", app.tree());
}

#[component]
fn TabbedForm() -> Widget {
    ui! {
        Tabs(children: [
            Tab(title: "Chat", child: Stacked(initial: Route::Form)),
            Tab(title: "Plain", child: Form()),
        ])
    }
}

#[test]
fn a_tab_bar_is_not_counted_twice() {
    let mut app = TestApp::new(TabbedForm::new());
    assert_eq!(
        send_y(&app),
        WINDOW.height - BAR_HEIGHT - BUTTON,
        "{}",
        app.tree()
    );
    app.show_keyboard(KEYBOARD);
    // The keyboard covers the tab bar: the button sits on the keyboard.
    assert_eq!(
        send_y(&app),
        WINDOW.height - KEYBOARD - BUTTON,
        "{}",
        app.tree()
    );
    // A keyboard lower than the tab bar changes nothing.
    app.show_keyboard(BAR_HEIGHT / 2.0);
    assert_eq!(
        send_y(&app),
        WINDOW.height - BAR_HEIGHT - BUTTON,
        "{}",
        app.tree()
    );
}

#[test]
fn a_tab_without_a_navigator_avoids_it_too() {
    let mut app = TestApp::new(TabbedForm::new());
    app.select_tab(0, 1);
    app.show_keyboard(KEYBOARD);
    assert_eq!(
        send_y(&app),
        WINDOW.height - KEYBOARD - BUTTON,
        "{}",
        app.tree()
    );
}

#[component]
fn Bare(avoid: bool) -> Widget {
    if avoid {
        ui! { KeyboardAvoidingView(child: Form()) }
    } else {
        ui! { Form() }
    }
}

#[test]
fn keyboard_avoiding_view_outside_a_navigator() {
    let mut app = TestApp::new(Bare::new().avoid(true));
    app.show_keyboard(KEYBOARD);
    assert_eq!(
        send_y(&app),
        WINDOW.height - KEYBOARD - BUTTON,
        "{}",
        app.tree()
    );

    drop(app);

    // Without it, nothing moves.
    let mut app = TestApp::new(Bare::new().avoid(false));
    app.show_keyboard(KEYBOARD);
    assert_eq!(send_y(&app), WINDOW.height - BUTTON, "{}", app.tree());
}

fn wrapped(_: &Route) -> Widget {
    ui! { KeyboardAvoidingView(child: Form()) }
}

#[component]
fn WrappedInScreen() -> Widget {
    ui! { Navigator(initial: Route::Form, builder: wrapped) }
}

#[test]
fn keyboard_avoiding_view_in_a_screen_adds_nothing() {
    let mut app = TestApp::new(WrappedInScreen::new());
    app.show_keyboard(KEYBOARD);
    assert_eq!(
        send_y(&app),
        WINDOW.height - KEYBOARD - BUTTON,
        "{}",
        app.tree()
    );
}

#[component]
fn Inset() -> Widget {
    let keyboard = use_keyboard_inset();
    ui! {
        Column(children: [
            Text("keyboard {keyboard}"),
            SafeArea(top: false, child: Text("safe")),
        ])
    }
}

fn inset(_: &Route) -> Widget {
    ui! { Inset() }
}

#[component]
fn InsetApp() -> Widget {
    ui! { Navigator(initial: Route::Form, builder: inset) }
}

#[test]
fn the_inset_is_readable_and_covers_the_bottom_safe_area() {
    let mut app = TestApp::new(InsetApp::new());
    app.set_window(WindowMetrics {
        size: WINDOW,
        safe_area: EdgeInsets::only(0, 24, 0, 16),
        ..WindowMetrics::default()
    });
    assert!(app.shape().contains("keyboard 0"), "{}", app.shape());
    let safe = app.text_node("safe");
    let before = app.frame(safe).height;
    app.show_keyboard(KEYBOARD);
    assert!(app.shape().contains("keyboard 300"), "{}", app.shape());
    // The keyboard covers the home indicator: no bottom padding for it.
    assert_eq!(app.frame(safe).height, before, "{}", app.tree());
}

#[test]
fn a_bad_inset_is_taken_as_hidden() {
    let mut app = TestApp::new(InsetApp::new());
    app.show_keyboard(f32::NAN);
    assert!(app.shape().contains("keyboard 0"), "{}", app.shape());
    app.show_keyboard(-5.0);
    assert!(app.shape().contains("keyboard 0"), "{}", app.shape());
}
