//! The system color scheme (light or dark), on the mock backend.

use std::cell::RefCell;
use std::rc::Rc;

use nilk::StyleProp;
use nilk::prelude::*;
use nilk_test::TestApp;

const LIGHT_BG: Color = Colors::WHITE;
const DARK_BG: Color = Colors::BLACK;

#[component]
fn Screen() -> Widget {
    let scheme = use_color_scheme();
    Container::new()
        .color(scheme.pick(LIGHT_BG, DARK_BG))
        .child(Text::new(format!("scheme {scheme:?}")))
        .into()
}

#[test]
fn light_until_the_platform_says_otherwise() {
    let app = TestApp::new(Screen::new());
    assert!(app.tree().contains("scheme Light"), "{}", app.tree());
    assert!(
        app.backend
            .find_styled(&StyleProp::Background(LIGHT_BG))
            .is_some()
    );
}

#[test]
fn switching_modes_re_renders() {
    let mut app = TestApp::new(Screen::new());
    app.set_color_scheme(ColorScheme::Dark);
    assert!(app.tree().contains("scheme Dark"), "{}", app.tree());
    assert!(
        app.backend
            .find_styled(&StyleProp::Background(DARK_BG))
            .is_some()
    );
    assert!(
        app.backend
            .find_styled(&StyleProp::Background(LIGHT_BG))
            .is_none()
    );
    app.set_color_scheme(ColorScheme::Light);
    assert!(app.tree().contains("scheme Light"), "{}", app.tree());
}

#[test]
fn starts_in_dark_mode_without_a_light_frame() {
    let mut app = TestApp::with_color_scheme(Screen::new(), ColorScheme::Dark);
    assert!(app.tree().contains("scheme Dark"), "{}", app.tree());
    let log = app.log().join("\n");
    assert!(log.contains(&DARK_BG.to_string()), "{log}");
    assert!(!log.contains(&LIGHT_BG.to_string()), "{log}");
}

#[test]
fn effects_that_read_it_run_on_change_only() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = seen.clone();
    let mut app = TestApp::with(move || {
        let s = s.clone();
        use_effect(move || s.borrow_mut().push(use_color_scheme()));
        ui! { Text("x") }
    });
    app.set_color_scheme(ColorScheme::Dark);
    app.set_color_scheme(ColorScheme::Dark); // no change: no run
    app.set_color_scheme(ColorScheme::Light);
    assert_eq!(
        *seen.borrow(),
        [ColorScheme::Light, ColorScheme::Dark, ColorScheme::Light]
    );
}

#[test]
fn pick_and_is_dark() {
    assert_eq!(ColorScheme::Light.pick(1, 2), 1);
    assert_eq!(ColorScheme::Dark.pick(1, 2), 2);
    assert!(ColorScheme::Dark.is_dark());
    assert!(!ColorScheme::default().is_dark());
}

// The palette example in docs/styling.mdx.
#[derive(Clone, Copy)]
struct Palette {
    background: Color,
    text: Color,
}

const LIGHT: Palette = Palette {
    background: Colors::WHITE,
    text: Colors::BLACK,
};
const DARK: Palette = Palette {
    background: Color::new(0xFF1C_1C1E),
    text: Colors::WHITE,
};

fn palette() -> Palette {
    use_color_scheme().pick(LIGHT, DARK)
}

#[component]
fn Card() -> Widget {
    let p = palette();
    Container::new()
        .color(p.background)
        .child(Text::new("Hello").style(TextStyle::new().color(p.text)))
        .into()
}

#[component]
fn Cards() -> Widget {
    // No props: the cards aren't re-rendered by their parent, only by the
    // scheme they read.
    ui! { Column(children: [Card(), Card()]) }
}

#[test]
fn a_palette_function_updates_every_caller() {
    let mut app = TestApp::new(Cards::new());
    app.set_color_scheme(ColorScheme::Dark);
    let dark = StyleProp::Background(DARK.background);
    assert!(app.backend.find_styled(&dark).is_some(), "{}", app.tree());
    assert!(
        app.backend
            .find_styled(&StyleProp::Background(LIGHT.background))
            .is_none(),
        "{}",
        app.tree()
    );
}
