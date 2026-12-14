//! The system text size (Android Font size, iOS Dynamic Type), on the
//! mock backend: at 1.0 a character is 8 px wide and a line 20 px high.

use std::cell::RefCell;
use std::rc::Rc;

use nilk::prelude::*;
use nilk::{Size, component_fn};
use nilk_test::TestApp;

#[component]
fn Label() -> Widget {
    ui! { Center(child: Text("Hello")) }
}

fn text_size(app: &TestApp) -> Size {
    let r = app.frame(app.text_node("Hello"));
    Size::new(r.width, r.height)
}

#[test]
fn text_is_measured_at_the_system_scale() {
    let app = TestApp::new(Label::new());
    assert_eq!(text_size(&app), Size::new(40, 20));
    drop(app);
    let app = TestApp::with_text_scale(Label::new(), 2.0);
    assert_eq!(text_size(&app), Size::new(80, 40));
}

#[test]
fn changing_the_scale_lays_text_out_again() {
    let mut app = TestApp::new(Label::new());
    app.log();
    app.set_text_scale(2.0);
    assert_eq!(text_size(&app), Size::new(80, 40));
    // The layout is sent again, so a native view applies the new size.
    let log = app.log().join("\n");
    assert!(log.contains("set_text_layout"), "{log}");
    app.set_text_scale(1.0);
    assert_eq!(text_size(&app), Size::new(40, 20));
}

#[test]
fn styled_text_scales_from_its_own_size() {
    let mut app = TestApp::with(|| {
        ui! { Center(child: Text("Hello", style: TextStyle::new().font_size(32))) }
    });
    assert_eq!(text_size(&app), Size::new(80, 40));
    app.set_text_scale(1.5);
    assert_eq!(text_size(&app), Size::new(120, 60));
}

#[test]
fn larger_text_wraps_sooner() {
    // 20 characters: 160 px at 1.0, 320 px at 2.0, in a 200 px box.
    let render = || {
        ui! {
            Center(child: SizedBox(width: 200, child: Text("aaaa bbbb cccc dddd")))
        }
    };
    let app = TestApp::with(render);
    let one_line = app.frame(app.text_node("aaaa bbbb cccc dddd")).height;
    drop(app);
    let mut app = TestApp::new(component_fn(render));
    app.set_text_scale(2.0);
    let wrapped = app.frame(app.text_node("aaaa bbbb cccc dddd")).height;
    assert_eq!(one_line, 20.0);
    assert!(wrapped >= 80.0, "two or more 40 px lines, got {wrapped}");
}

#[test]
fn buttons_grow_with_the_text() {
    let mut app = TestApp::with(|| ui! { Center(child: Button(label: "Go")) });
    let button = app.button("Go");
    let small = app.frame(button);
    app.set_text_scale(2.0);
    let large = app.frame(app.button("Go"));
    assert!(
        large.width > small.width && large.height > small.height,
        "{small:?} {large:?}"
    );
}

#[test]
fn the_hook_re_renders_on_change_only() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = seen.clone();
    let mut app = TestApp::with(move || {
        let scale = use_text_scale();
        s.borrow_mut().push(scale);
        // Large text: stack instead of a row.
        if scale > 1.5 {
            ui! { Column(children: [Text("A"), Text("B")]) }
        } else {
            ui! { Row(children: [Text("A"), Text("B")]) }
        }
    });
    let a = app.text_node("A");
    let b = app.text_node("B");
    assert_eq!(app.frame(a).y, app.frame(b).y);
    app.set_text_scale(2.0);
    app.set_text_scale(2.0); // no change: no render
    let a = app.text_node("A");
    let b = app.text_node("B");
    assert!(app.frame(b).y > app.frame(a).y);
    assert_eq!(*seen.borrow(), [1.0, 2.0]);
}

#[test]
fn a_scale_that_is_not_a_positive_number_is_1() {
    let mut app = TestApp::with_text_scale(Label::new(), 2.0);
    app.set_text_scale(0.0);
    assert_eq!(text_size(&app), Size::new(40, 20));
    app.set_text_scale(2.0);
    app.set_text_scale(f32::NAN);
    assert_eq!(text_size(&app), Size::new(40, 20));
}

// The example in docs/styling.mdx.
#[component]
fn Price(name: String, price: String) -> Widget {
    if use_text_scale() > 1.5 {
        ui! { Column(children: [Text(name), Text(price)]) }
    } else {
        ui! { Row(children: [Text(name), Spacer(), Text(price)]) }
    }
}

#[test]
fn the_docs_example_stacks_at_large_sizes() {
    let render = || ui! { Price(name: "Tea".to_string(), price: "$3".to_string()) };
    let mut app = TestApp::with(render);
    let (tea, price) = (app.text_node("Tea"), app.text_node("$3"));
    assert_eq!(app.frame(tea).y, app.frame(price).y);
    app.set_text_scale(2.0);
    let (tea, price) = (app.text_node("Tea"), app.text_node("$3"));
    assert!(app.frame(price).y > app.frame(tea).y, "{}", app.tree());
}

#[test]
fn max_font_scale_caps_the_growth() {
    // 5 characters at 16 px: 40 x 20 at 1.0.
    let mut app = TestApp::with(|| {
        ui! { Center(child: Text("Hello", style: TextStyle::new().max_font_scale(1.5))) }
    });
    app.set_text_scale(1.25);
    assert_eq!(text_size(&app), Size::new(50, 25));
    app.set_text_scale(3.0);
    assert_eq!(text_size(&app), Size::new(60, 30));
}

#[test]
fn max_font_scale_1_opts_out() {
    let mut app = TestApp::with(|| {
        ui! { Center(child: Text("Hello", style: TextStyle::new().max_font_scale(1.0))) }
    });
    app.set_text_scale(2.0);
    assert_eq!(text_size(&app), Size::new(40, 20));
}

#[test]
fn a_run_can_cap_itself() {
    // "ab" at 1.0 is 16 px wide; at 2.0 the capped "b" stays 8 px.
    let mut app = TestApp::with(|| {
        let text = TextSpan::new().children([
            TextSpan::new().text("a"),
            TextSpan::new()
                .text("b")
                .style(TextStyle::new().max_font_scale(1.0)),
        ]);
        ui! { Center(child: Text::rich(text)) }
    });
    app.set_text_scale(2.0);
    let node = app.nth(nilk::NodeKind::Text, 0);
    assert_eq!(app.frame(node).width, 24.0);
}

#[test]
fn the_react_native_style_takes_max_font_size_multiplier() {
    let mut app = TestApp::with(|| {
        let style = Style::new().max_font_size_multiplier(1.0);
        ui! { Center(child: Text("Hello", style: style)) }
    });
    app.set_text_scale(2.0);
    assert_eq!(text_size(&app), Size::new(40, 20));
}

#[test]
fn font_scale_ignores_a_cap_that_is_not_a_positive_number() {
    assert_eq!(TextStyle::new().font_scale(2.0), 2.0);
    assert_eq!(TextStyle::new().max_font_scale(1.5).font_scale(2.0), 1.5);
    assert_eq!(TextStyle::new().max_font_scale(1.5).font_scale(0.8), 0.8);
    assert_eq!(TextStyle::new().max_font_scale(0.0).font_scale(2.0), 2.0);
    assert_eq!(
        TextStyle::new().max_font_scale(f32::NAN).font_scale(2.0),
        2.0
    );
}

#[test]
fn the_docs_badge_example() {
    let mut app = TestApp::with(|| {
        ui! { Center(child: Text("3", style: TextStyle::new().font_size(12).max_font_scale(1.3))) }
    });
    app.set_text_scale(2.0);
    let node = app.text_node("3");
    // 12 px x 1.3 = 15.6 px: one character 7.8 px wide.
    assert!((app.frame(node).width - 7.8).abs() < 0.01, "{}", app.tree());
}
