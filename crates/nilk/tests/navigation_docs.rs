//! The examples of `site/src/docs/navigation.mdx`, as they are there, so
//! they keep compiling, each with a check of what the page says it does.
//! (Links and file-based routing are in `link.rs` and `routing.rs`.)

use nilk::prelude::*;
use nilk_test::TestApp;

mod intro {
    use super::*;

    #[derive(Clone, PartialEq)]
    pub enum Route {
        List,
        Edit(u32),
    }

    #[component]
    pub fn App() -> Widget {
        ui! {
            Navigator(initial: Route::List, header: true, builder: |route: &Route| match route {
                Route::List => ui! { NoteList() },
                Route::Edit(id) => ui! { Editor(id: *id) },
            })
        }
    }

    #[component]
    fn NoteList() -> Widget {
        use_screen_options(ScreenOptions::new().title("Notes"));
        let nav = use_navigator::<Route>();
        ui! { Button(label: "Open", on_pressed: move |_| nav.push(Route::Edit(1))) }
    }

    #[component]
    fn Editor(id: u32) -> Widget {
        use_screen_options(ScreenOptions::new().title(format!("Note {id}")));
        ui! { Text("Editing note {id}") }
    }

    #[component]
    pub fn RsxApp() -> Widget {
        rsx! {
            <Navigator initial={Route::List} header={true} builder={|route: &Route| match route {
                Route::List => ui! { NoteList() },
                Route::Edit(id) => ui! { Editor(id: *id) },
            }} />
        }
    }
}

#[test]
fn intro_opens_a_screen_with_a_header() {
    // One app per thread at a time: each is dropped before the next.
    {
        let mut app = TestApp::new(intro::App::new());
        assert!(
            app.shape().contains("Screen \"Notes\" header"),
            "{}",
            app.shape()
        );
        app.press_button("Open");
        assert!(
            app.shape().contains("Screen \"Note 1\" header"),
            "{}",
            app.shape()
        );
        assert!(app.back());
    }
    let rsx = TestApp::new(intro::RsxApp::new());
    assert!(rsx.shape().contains("Screen \"Notes\" header"));
}

mod results {
    use super::*;

    #[derive(Clone, PartialEq)]
    pub enum Route {
        List,
        Edit(u32),
        New,
    }

    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Edited {
        Saved,
        Deleted,
    }

    #[component]
    fn NoteList() -> Widget {
        let nav = use_navigator::<Route>();
        let message = use_signal(String::new);
        ui! {
            Column(children: [
                Text(message()),
                Button(label: "Edit", on_pressed: move |_| {
                    spawn_then(nav.push_for_result::<Edited>(Route::Edit(1)), move |edited| {
                        message.set(match edited {
                            Some(Edited::Saved) => "Saved.".into(),
                            Some(Edited::Deleted) => "Deleted.".into(),
                            None => String::new(),
                        });
                    });
                }),
                // From "Modals".
                Button(label: "New note", on_pressed: move |_| {
                    spawn_then(nav.present_for_result::<Edited>(Route::New), move |edited| {
                        message.set(if edited.is_some() { "Saved." } else { "" }.into());
                    });
                }),
            ])
        }
    }

    #[component]
    fn Editor(id: u32) -> Widget {
        let nav = use_navigator::<Route>();
        ui! {
            Column(children: [
                Text("Note {id}"),
                Button(label: "Save", on_pressed: move |_| { nav.pop_with(Edited::Saved); }),
                Button(label: "Delete", on_pressed: move |_| { nav.pop_with(Edited::Deleted); }),
            ])
        }
    }

    #[component]
    pub fn App() -> Widget {
        ui! {
            Navigator(initial: Route::List, header: true, builder: |route: &Route| match route {
                Route::List => ui! { NoteList() },
                Route::Edit(id) => ui! { Editor(id: *id) },
                Route::New => ui! { Editor(id: 0u32) },
            })
        }
    }
}

#[test]
fn results_come_back_and_back_gives_none() {
    let mut app = TestApp::new(results::App::new());
    app.press_button("Edit");
    app.press_button("Delete");
    app.settle();
    assert!(app.shape().contains("Deleted."), "{}", app.shape());
    app.press_button("Edit");
    assert!(app.back());
    app.settle();
    assert!(!app.shape().contains("Deleted."), "{}", app.shape());
}

#[test]
fn a_modal_comes_up_and_gives_a_result() {
    let mut app = TestApp::new(results::App::new());
    app.press_button("New note");
    assert!(app.shape().contains("header modal"), "{}", app.shape());
    app.press_button("Save");
    app.settle();
    assert!(app.shape().contains("Saved."), "{}", app.shape());
}

mod headers {
    use super::*;

    #[derive(Clone, PartialEq)]
    pub enum Route {
        Edit(u32),
        Welcome,
    }

    #[component]
    fn Editor(id: u32) -> Widget {
        use_screen_options(ScreenOptions::new().title(format!("Note {id}")));
        ui! { Text("Editing note {id}") }
    }

    #[component]
    fn Welcome() -> Widget {
        use_screen_options(ScreenOptions::new().header(false));
        ui! { SafeArea(child: Text("Welcome")) }
    }

    #[component]
    pub fn App(initial: Route) -> Widget {
        ui! {
            Navigator(initial: initial, header: true, builder: |route: &Route| match route {
                Route::Edit(id) => ui! { Editor(id: *id) },
                Route::Welcome => ui! { Welcome() },
            })
        }
    }
}

#[test]
fn a_screen_sets_its_title_or_hides_its_header() {
    {
        let app = TestApp::new(headers::App::new().initial(headers::Route::Edit(2)));
        assert!(
            app.shape().contains("Screen \"Note 2\" header"),
            "{}",
            app.shape()
        );
    }
    let app = TestApp::new(headers::App::new().initial(headers::Route::Welcome));
    assert!(!app.shape().contains("header"), "{}", app.shape());
}

mod back {
    use super::*;

    #[component]
    pub fn EditForm() -> Widget {
        let dirty = use_signal(|| false);
        let asking = use_signal(|| false);
        use_back_handler(move || {
            if dirty() && !asking() {
                asking.set(true);
                true // handled: don't pop
            } else {
                false
            }
        });
        ui! {
            Column(children: [
                Button(label: "Edit", on_pressed: move |_| dirty.set(true)),
                if asking() { Text("Discard your changes? Press back again.") },
            ])
        }
    }
}

#[test]
fn a_back_handler_asks_first() {
    let mut app = TestApp::new(back::EditForm::new());
    assert!(!app.back());
    app.press_button("Edit");
    assert!(app.back());
    assert!(app.shape().contains("Discard"), "{}", app.shape());
    assert!(!app.back());
}

mod deep_links {
    use super::*;

    #[derive(Clone, PartialEq)]
    pub enum Route {
        List,
        Edit(u32),
    }

    fn parse(url: &str) -> Option<Vec<Route>> {
        let id = link_path(url).strip_prefix("/edit/")?.parse().ok()?;
        Some(vec![Route::List, Route::Edit(id)])
    }

    fn screens(route: &Route) -> Widget {
        match route {
            Route::List => ui! { Text("List") },
            Route::Edit(id) => ui! { Text("Edit {id}") },
        }
    }

    #[component]
    fn LastLink() -> Widget {
        let last = use_signal(String::new);
        use_deep_link(move |url| last.set(url.to_owned()));
        ui! { Text("Opened with {last}") }
    }

    #[component]
    pub fn App() -> Widget {
        ui! {
            Column(children: [
                LastLink(),
                Expanded(child: Navigator(initial: Route::List, header: true, deep_link: parse, builder: screens)),
            ])
        }
    }
}

#[test]
fn a_deep_link_opens_its_screens() {
    let mut app = TestApp::opened_with(deep_links::App::new(), "notes://edit/3");
    assert!(app.shape().contains("Edit 3"), "{}", app.shape());
    assert!(
        app.shape().contains("Opened with notes://edit/3"),
        "{}",
        app.shape()
    );
    assert!(app.back());
    assert!(app.shape().contains("List"), "{}", app.shape());
    app.open_url("notes://edit/4");
    assert!(app.shape().contains("Edit 4"), "{}", app.shape());
}

mod saved {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, PartialEq, Serialize, Deserialize)]
    pub enum Route {
        List,
        Edit(u32),
    }

    #[component]
    fn List() -> Widget {
        let nav = use_navigator::<Route>();
        ui! { Button(label: "Edit", on_pressed: move |_| nav.push(Route::Edit(1))) }
    }

    fn screens(route: &Route) -> Widget {
        match route {
            Route::List => ui! { List() },
            Route::Edit(id) => ui! { Text("Edit {id}") },
        }
    }

    #[component]
    pub fn App() -> Widget {
        ui! { Navigator(initial: Route::List, saved: "notes", builder: screens) }
    }
}

#[test]
fn a_saved_stack_comes_back() {
    let state = {
        let mut app = TestApp::new(saved::App::new());
        app.press_button("Edit");
        app.save_state()
    };
    let app = TestApp::restored(saved::App::new(), &state);
    assert!(app.shape().contains("Edit 1"), "{}", app.shape());
}

mod tabs {
    use super::*;

    #[component]
    fn Welcome() -> Widget {
        let tabs = use_tabs();
        ui! { Button(label: "Go to settings", on_pressed: move |_| tabs.select(1)) }
    }

    #[component]
    pub fn App() -> Widget {
        ui! {
            Tabs(children: [
                Tab(title: "Home", child: Welcome()),
                Tab(title: "Settings", child: Text("Settings")),
            ])
        }
    }
}

#[test]
fn use_tabs_selects_a_tab() {
    let mut app = TestApp::new(tabs::App::new());
    app.press_button("Go to settings");
    assert!(
        app.shape().contains("Screen \"Home\" hidden"),
        "{}",
        app.shape()
    );
}

mod flutter {
    use super::*;

    #[component]
    pub fn App() -> Widget {
        ui! { Navigator(home: || ui! { Home() }) }
    }

    #[component]
    fn Home() -> Widget {
        let nav = Navigator::of();
        let answer = use_signal(|| String::from("?"));
        ui! {
            Column(children: [
                Text("Answer: {answer}"),
                Button(label: "Ask", on_pressed: move |_| {
                    let route = PageRoute::new(|| ui! { Question() });
                    spawn_then(nav.push_for_result::<bool>(route), move |yes| {
                        answer.set(format!("{yes:?}"));
                    });
                }),
            ])
        }
    }

    #[component]
    fn Question() -> Widget {
        let nav = Navigator::of();
        ui! { Button(label: "Yes", on_pressed: move |_| { nav.pop_with(true); }) }
    }
}

#[test]
fn flutter_style() {
    let mut app = TestApp::new(flutter::App::new());
    app.press_button("Ask");
    app.press_button("Yes");
    app.settle();
    assert!(
        app.shape().contains("Answer: Some(true)"),
        "{}",
        app.shape()
    );
}

mod react_native {
    use super::*;

    #[derive(Clone, PartialEq)]
    struct Item {
        id: u32,
    }

    #[component]
    pub fn App() -> Widget {
        rsx! {
            <NavigationContainer>
                <StackNavigator initial_route="Home">
                    <StackScreen name="Home" component={Home::new} />
                    <StackScreen
                        name="Details"
                        component={Details::new}
                        options={ScreenOptions::new().title("Item")}
                    />
                </StackNavigator>
            </NavigationContainer>
        }
    }

    #[component]
    fn Home() -> Widget {
        let navigation = use_navigation();
        rsx! {
            <Button label="Open item 4" on_press={move |_| navigation.navigate("Details", Item { id: 4 })} />
        }
    }

    #[component]
    fn Details() -> Widget {
        let item = use_route_params::<Item>();
        rsx! { <Text>"Item {item.map_or(0, |i| i.id)}"</Text> }
    }
}

#[test]
fn react_native_style() {
    let mut app = TestApp::new(react_native::App::new());
    assert!(
        app.shape().contains("Screen \"Home\" header"),
        "{}",
        app.shape()
    );
    app.press_button("Open item 4");
    assert!(
        app.shape().contains("Screen \"Item\" header"),
        "{}",
        app.shape()
    );
    assert!(app.shape().contains("Item 4"), "{}", app.shape());
}
