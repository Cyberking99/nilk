//! The login demo on the mock backend.

use nilk::{Event, NodeKind, PropValue, Size, Widget};
use nilk_login::{builders, can_sign_in, email_error, ui_syntax};
use nilk_test::TestApp;

/// The Show/Hide toggle (a `GestureDetector` around the text).
fn toggle(app: &TestApp) -> nilk::NodeId {
    let text = app
        .backend
        .find(|k, t, _| k == NodeKind::Text && (t == "Show" || t == "Hide"))
        .expect("the toggle");
    app.backend.parent(text).unwrap()
}

/// Types, toggles, signs in and out; returns every op and the final tree.
fn script(root: Widget) -> (Vec<String>, String) {
    let mut app = TestApp::new(root);
    let mut log = app.log();
    let mut step = |app: &mut TestApp, f: &dyn Fn(&mut TestApp)| {
        f(app);
        log.extend(app.log());
    };
    step(&mut app, &|a| {
        let logo = a.nth(NodeKind::Image, 0);
        a.send(logo, Event::ImageLoaded(Size::new(144, 144)));
    });
    step(&mut app, &|a| a.type_text(a.field(0), "ada"));
    step(&mut app, &|a| a.type_text(a.field(0), "ada@example.com"));
    step(&mut app, &|a| a.type_text(a.field(1), "secret!"));
    step(&mut app, &|a| {
        let t = toggle(a);
        a.tap(t, 1.0, 1.0)
    });
    step(&mut app, &|a| a.press_button("Sign in"));
    let tree = app.shape();
    step(&mut app, &|a| a.press_button("Sign out"));
    (log, tree)
}

#[test]
fn ui_and_builder_versions_emit_identical_ops() {
    let (a, tree_a) = script(ui_syntax::App::new().into());
    let (b, tree_b) = script(builders::App::new().into());
    assert_eq!(a, b);
    assert_eq!(tree_a, tree_b);
    assert!(
        tree_a.contains("Text \"Signed in as ada@example.com\""),
        "{tree_a}"
    );
}

#[test]
fn validation() {
    assert_eq!(email_error(""), None);
    assert!(email_error("ada").is_some());
    assert!(email_error("@x.io").is_some());
    assert!(email_error("ada@x").is_some());
    assert_eq!(email_error("ada@x.io"), None);
    assert!(!can_sign_in("ada@x.io", "12345"));
    assert!(can_sign_in("ada@x.io", "123456"));
}

#[test]
fn the_form() {
    let mut app = TestApp::new(ui_syntax::App::new());
    let sign_in = app.button("Sign in");
    let enabled =
        |app: &TestApp| app.backend.prop(sign_in, "enabled") != Some(&PropValue::Bool(false));
    assert!(!enabled(&app));

    let (email, password) = (app.field(0), app.field(1));
    assert_eq!(
        app.backend.prop(email, "hint"),
        Some(&PropValue::Str("you@example.com".into()))
    );
    app.type_text(email, "ada");
    app.text_node("Enter a valid email address");
    app.type_text(email, "ada@example.com");
    assert!(
        app.backend
            .find(|_, t, _| t.starts_with("Enter a valid"))
            .is_none()
    );

    assert_eq!(
        app.backend.prop(password, "obscure"),
        Some(&PropValue::Bool(true))
    );
    app.type_text(password, "secret!");
    assert!(enabled(&app));
    // "Show" reveals the password.
    let t = toggle(&app);
    app.tap(t, 1.0, 1.0);
    assert_eq!(
        app.backend.prop(password, "obscure"),
        Some(&PropValue::Bool(false))
    );
    app.text_node("Hide");

    // Submitting from the keyboard signs in.
    app.submit(password);
    app.text_node("Signed in as ada@example.com");
    // Signing out shows an empty form again.
    app.press_button("Sign out");
    assert_eq!(
        app.backend.prop(app.field(1), "value"),
        Some(&PropValue::Str(String::new()))
    );
}

#[test]
fn the_card_follows_the_system_mode() {
    use nilk::{ColorScheme, StyleProp};
    use nilk_login::card_for;
    // The fields take the theme's text color, so a white card in dark mode
    // would hide what's typed (#205).
    let mut app = TestApp::new(ui_syntax::App::new());
    let card = |app: &TestApp, scheme| {
        let d = StyleProp::Decoration(card_for(scheme));
        app.backend.find_styled(&d).is_some()
    };
    assert!(card(&app, ColorScheme::Light));
    app.set_color_scheme(ColorScheme::Dark);
    assert!(card(&app, ColorScheme::Dark));
    assert!(!card(&app, ColorScheme::Light));
    app.set_color_scheme(ColorScheme::Light);
    assert!(card(&app, ColorScheme::Light));
}
