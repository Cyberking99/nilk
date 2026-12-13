//! File-based routing: `routes!` over `tests/routing/app`.

use nilk_test::TestApp;

nilk::routes!("tests/routing/app");

fn tap_link(app: &mut TestApp, label: &str) {
    let text = app.text_node(label);
    let link = app.backend.parent(text).expect("the link's view");
    app.tap(link, 1.0, 1.0);
}

#[test]
fn files_become_routes() {
    assert_eq!(Route::from_href("/"), Some(Route::Index));
    assert_eq!(Route::from_href("/settings"), Some(Route::Settings));
    assert_eq!(Route::from_href("/notes"), Some(Route::Notes));
    assert_eq!(Route::from_href("/notes/7"), Some(Route::NotesId { id: 7 }));
    // A static page beats a param.
    assert_eq!(Route::from_href("/notes/new"), Some(Route::NotesNew));
    // A param that doesn't parse matches nothing.
    assert_eq!(Route::from_href("/notes/seven"), None);
    assert_eq!(Route::from_href("/nowhere"), None);
    // Deep-link URLs, trailing slashes and queries.
    assert_eq!(
        Route::from_href("myapp://notes/7/?from=mail"),
        Some(Route::NotesId { id: 7 })
    );
}

#[test]
fn hrefs_round_trip() {
    let user = Route::UsersName {
        name: "ada lovelace/1".into(),
    };
    assert_eq!(user.href(), "/users/ada%20lovelace%2F1");
    assert_eq!(Route::from_href(&user.href()), Some(user));
    assert_eq!(Route::NotesId { id: 3 }.to_string(), "/notes/3");
    assert_eq!(Route::Index.href(), "/");
}

#[test]
fn a_stack_is_the_pages_above_then_the_page() {
    assert_eq!(
        Route::NotesId { id: 3 }.stack(),
        [Route::Index, Route::Notes, Route::NotesId { id: 3 }]
    );
    assert_eq!(Route::Index.stack(), [Route::Index]);
}

#[test]
fn the_router_starts_at_index_and_follows_links() {
    let mut app = TestApp::new(Router::new());
    assert!(app.tree().contains("Home"), "{}", app.tree());
    tap_link(&mut app, "note 3");
    assert!(app.tree().contains("Note 3"), "{}", app.tree());
    tap_link(&mut app, "next");
    assert!(app.tree().contains("Note 4"), "{}", app.tree());
    assert!(app.back());
    tap_link(&mut app, "settings");
    assert!(app.tree().contains("Settings"), "{}", app.tree());
    assert!(app.back());
    tap_link(&mut app, "ada");
    assert!(app.tree().contains("User ada lovelace"), "{}", app.tree());
}

#[test]
fn a_deep_link_opens_the_pages_above_too() {
    let mut app = TestApp::opened_with(Router::new(), "myapp://notes/5");
    assert!(app.tree().contains("Note 5"), "{}", app.tree());
    assert!(app.back());
    assert!(app.tree().contains("All notes"), "{}", app.tree());
    assert!(app.back());
    assert!(app.tree().contains("Home"), "{}", app.tree());
}

#[test]
fn groups_add_no_segment() {
    assert_eq!(Route::from_href("/profile"), Some(Route::Profile));
    assert_eq!(Route::Profile.href(), "/profile");
    assert_eq!(Route::from_href("/account/profile"), None);
}

#[test]
fn layouts_wrap_their_folders_pages() {
    let mut app = TestApp::new(Router::new());
    // The root layout is around everything.
    assert!(app.tree().contains("App frame"), "{}", app.tree());
    assert!(!app.tree().contains("Notes section"), "{}", app.tree());
    tap_link(&mut app, "note 3");
    let tree = app.tree();
    assert!(
        tree.contains("Notes section") && tree.contains("Note 3"),
        "{tree}"
    );
    // Next to notes/, not in it.
    app.back();
    tap_link(&mut app, "settings");
    assert!(!app.tree().contains("Notes section"), "{}", app.tree());
}

#[test]
fn a_group_layout_sees_the_root_layouts_context() {
    let app = TestApp::opened_with(Router::new(), "myapp://profile");
    let tree = app.tree();
    assert!(
        tree.contains("Account, dark") && tree.contains("Profile"),
        "{tree}"
    );
}

#[test]
fn layouts_nest_outermost_first() {
    let app = TestApp::opened_with(Router::new(), "myapp://notes/archive");
    let tree = app.tree();
    let section = tree.find("Notes section").expect(&tree);
    let archive = tree.find("Archive").expect(&tree);
    let page = tree.find("Archived notes").expect(&tree);
    assert!(section < archive && archive < page, "{tree}");
}
