//! The tabs example on the mock backend: each tab's screen gets its icons,
//! and every icon is in `assets/`.

use nilk::{NodeKind, PropValue};
use nilk_tabs::App;
use nilk_test::TestApp;

#[test]
fn every_tab_has_an_icon_that_exists() {
    let app = TestApp::new(App::new());
    let tabs = app.nth(NodeKind::Tabs, 0);
    let screens = app.backend.children(tabs);
    assert_eq!(screens.len(), 3, "{}", app.shape());
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    for &screen in screens {
        for name in ["tab_icon", "tab_selected_icon"] {
            if let Some(PropValue::Str(path)) = app.backend.prop(screen, name) {
                assert!(assets.join(path).is_file(), "{name} {path} is missing");
            }
        }
        assert!(
            matches!(
                app.backend.prop(screen, "tab_icon"),
                Some(PropValue::Str(_))
            ),
            "{}",
            app.shape()
        );
    }
}
