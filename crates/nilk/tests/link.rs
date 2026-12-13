//! `Link`: hrefs and typed routes, `as_child`, nested navigators and
//! external URLs.

use nilk::prelude::*;
use nilk_test::{MockPlatform, TestApp};

#[derive(Clone, Debug, PartialEq)]
enum Route {
    Home,
    Note(u32),
}

/// Takes `/notes/3` from a link and `notes://notes/3` from a deep link.
fn parse(url: &str) -> Option<Vec<Route>> {
    let id = link_path(url).strip_prefix("/notes/")?.parse().ok()?;
    Some(vec![Route::Home, Route::Note(id)])
}

fn screen(route: &Route, home: fn() -> Widget) -> Widget {
    match route {
        Route::Home => home(),
        Route::Note(id) => {
            let next = id + 1;
            ui! {
                Column(children: [
                    Text("Note {id}"),
                    Link(href: "/notes/{next}", replace: true, child: Text("next note")),
                ])
            }
        }
    }
}

fn app(home: fn() -> Widget) -> TestApp {
    TestApp::with(move || {
        ui! {
            Navigator(initial: Route::Home, deep_link: parse, builder: move |r: &Route| screen(r, home))
        }
    })
}

/// Taps the view a `Link` (without `as_child`) wraps around the text `label`.
fn tap_link(app: &mut TestApp, label: &str) {
    let text = app.text_node(label);
    let link = app.backend.parent(text).expect("the link's view");
    assert!(
        app.backend.listens(link, nilk::EventKind::Tap),
        "{}",
        app.tree()
    );
    app.tap(link, 1.0, 1.0);
}

#[test]
fn an_href_pushes_the_last_route_its_navigator_parses() {
    let mut app = app(|| ui! { Link(href: "/notes/3", child: Text("open")) });
    tap_link(&mut app, "open");
    assert!(app.tree().contains("Note 3"), "{}", app.tree());
    // Pushed on top of Home, not reset to [Home, Note]: back goes home once.
    assert!(app.back());
    assert!(app.tree().contains("open"), "{}", app.tree());
    assert!(!app.back());
}

#[test]
fn replace_swaps_the_top_screen() {
    let mut app = app(|| ui! { Link(href: "/notes/3", child: Text("open")) });
    tap_link(&mut app, "open");
    tap_link(&mut app, "next note");
    assert!(app.tree().contains("Note 4"), "{}", app.tree());
    assert!(app.back());
    assert!(app.tree().contains("open"), "{}", app.tree());
}

#[test]
fn deep_links_and_links_share_a_parser() {
    let mut app = app(|| ui! { Text("home") });
    app.open_url("notes://notes/8");
    assert!(app.tree().contains("Note 8"), "{}", app.tree());
}

#[test]
fn a_typed_route_needs_no_parser() {
    let mut app = TestApp::with(|| {
        ui! {
            Navigator(initial: Route::Home, builder: |r: &Route| match r {
                Route::Home => ui! { Link(to: { Route::Note(5) }, child: Text("open")) },
                Route::Note(id) => ui! { Text("Note {id}") },
            })
        }
    });
    tap_link(&mut app, "open");
    assert!(app.tree().contains("Note 5"), "{}", app.tree());
}

#[derive(Clone, Debug, PartialEq)]
enum Inner {
    List,
    Item(u32),
}

fn inner(url: &str) -> Option<Vec<Inner>> {
    let n = link_path(url).strip_prefix("/items/")?.parse().ok()?;
    Some(vec![Inner::Item(n)])
}

#[test]
fn an_href_the_nearest_navigator_doesnt_take_goes_up() {
    let mut app = TestApp::with(|| {
        let outer = |r: &Route| match r {
            Route::Home => ui! {
                Navigator(initial: Inner::List, deep_link: inner, builder: |r: &Inner| match r {
                    Inner::List => ui! {
                        Column(children: [
                            Link(href: "/items/2", child: Text("item")),
                            Link(href: "/notes/6", child: Text("note")),
                        ])
                    },
                    Inner::Item(n) => ui! { Text("Item {n}") },
                })
            },
            Route::Note(id) => ui! { Text("Note {id}") },
        };
        ui! { Navigator(initial: Route::Home, deep_link: parse, builder: outer) }
    });
    tap_link(&mut app, "item");
    assert!(app.tree().contains("Item 2"), "{}", app.tree());
    app.back();
    tap_link(&mut app, "note");
    assert!(app.tree().contains("Note 6"), "{}", app.tree());
}

#[test]
fn as_child_runs_a_buttons_own_press_first() {
    let mut app = TestApp::with(|| {
        let presses = use_signal(|| 0);
        provide_context(presses);
        ui! {
            Navigator(initial: Route::Home, deep_link: parse, builder: |r: &Route| match r {
                Route::Home => {
                    let mut presses = use_context::<Signal<i32>>().unwrap();
                    ui! {
                        Link(href: "/notes/1", as_child: true,
                            child: Button(label: "edit", on_pressed: move |_| presses += 1))
                    }
                }
                Route::Note(id) => {
                    let presses = use_context::<Signal<i32>>().unwrap();
                    ui! { Text("Note {id} after {presses} presses") }
                }
            })
        }
    });
    // The Button is the link: no view around it.
    let button = app.button("edit");
    assert_eq!(
        app.backend
            .parent(button)
            .map(|p| app.backend.listens(p, nilk::EventKind::Tap)),
        Some(false)
    );
    app.press_button("edit");
    assert!(
        app.tree().contains("Note 1 after 1 presses"),
        "{}",
        app.tree()
    );
}

#[test]
fn as_child_gives_a_button_without_a_handler_one() {
    let mut app =
        app(|| ui! { Link(href: "/notes/2", as_child: true, child: Button(label: "go")) });
    app.press_button("go");
    assert!(app.tree().contains("Note 2"), "{}", app.tree());
}

#[test]
fn as_child_leaves_a_disabled_button_alone() {
    let app = app(|| {
        ui! {
            Link(href: "/notes/2", as_child: true,
                child: Button(label: "go", on_pressed: None))
        }
    });
    let button = app.button("go");
    assert_eq!(
        app.backend.prop(button, "enabled"),
        Some(&nilk::PropValue::Bool(false))
    );
    assert!(!app.backend.listens(button, nilk::EventKind::Press));
}

#[test]
fn as_child_composes_with_a_gesture_detectors_tap() {
    let mut app = TestApp::with(|| {
        let taps = use_signal(|| 0);
        provide_context(taps);
        ui! {
            Navigator(initial: Route::Home, deep_link: parse, builder: |r: &Route| match r {
                Route::Home => {
                    let mut taps = use_context::<Signal<i32>>().unwrap();
                    ui! {
                        Link(href: "/notes/4", as_child: true,
                            child: GestureDetector(on_tap: move |_| taps += 1, child: Text("card")))
                    }
                }
                Route::Note(id) => {
                    let taps = use_context::<Signal<i32>>().unwrap();
                    ui! { Text("Note {id} after {taps} taps") }
                }
            })
        }
    });
    tap_link(&mut app, "card");
    assert!(app.tree().contains("Note 4 after 1 taps"), "{}", app.tree());
}

#[test]
fn as_child_makes_a_plain_child_tappable() {
    let mut app = app(|| ui! { Link(href: "/notes/9", as_child: true, child: Text("plain")) });
    tap_link(&mut app, "plain");
    assert!(app.tree().contains("Note 9"), "{}", app.tree());
}

#[component]
fn EditButton(label: String) -> Widget {
    let mut presses = use_signal(|| 0);
    ui! { Button(label: "{label} {presses}", on_pressed: move |_| presses += 1) }
}

#[test]
fn as_child_reaches_into_a_component() {
    let mut app = app(|| {
        ui! { Link(href: "/notes/7", as_child: true, child: EditButton(label: "edit".to_string())) }
    });
    assert!(app.tree().contains("edit 0"), "{}", app.tree());
    app.press_button("edit 0");
    assert!(app.tree().contains("Note 7"), "{}", app.tree());
    // The component kept its state while the link wrapped it.
    app.back();
    assert!(app.tree().contains("edit 1"), "{}", app.tree());
}

#[test]
fn an_href_no_navigator_takes_opens_through_url_launcher() {
    let native = MockPlatform::install();
    native.on("nilk.url_launcher", "launch", |_: String| Ok(true));
    let mut app = app(|| {
        ui! {
            Column(children: [
                Link(href: "https://nilk.dev/docs", child: Text("site")),
                Link(href: "/nowhere", child: Text("nowhere")),
            ])
        }
    });
    tap_link(&mut app, "site");
    tap_link(&mut app, "nowhere");
    app.settle();
    assert_eq!(
        native.args::<String>("nilk.url_launcher", "launch"),
        ["https://nilk.dev/docs"]
    );
    // Still home: neither link was a screen.
    assert!(app.tree().contains("site"), "{}", app.tree());
}

#[test]
fn ui_rsx_and_builders_make_the_same_link() {
    let trees: Vec<String> = [
        (|| ui! { Link(href: "/notes/1", as_child: true, child: Button(label: "go")) })
            as fn() -> Widget,
        || rsx! { <Link href="/notes/1" as_child><Button label="go" /></Link> },
        || {
            Link::new()
                .href("/notes/1")
                .as_child(true)
                .child(Button::new().label("go"))
                .into()
        },
    ]
    .into_iter()
    .map(|home| {
        let app = app(home);
        let tree = app.tree();
        drop(app);
        tree
    })
    .collect();
    assert_eq!(trees[0], trees[1]);
    assert_eq!(trees[0], trees[2]);
}
