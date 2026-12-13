//! Smoke-test the MCP Explorer on the mock backend.

use nilk::Widget;
use nilk_mcp_explorer::App;
use nilk_test::TestApp;

/// The home screen renders with no panics and shows the Connect button.
#[test]
fn home_screen_renders() {
    let root: Widget = App::new().into();
    let mut app = TestApp::new(root);
    let log = app.log();
    // The initial screen has a Connect button (disabled) and a TextField.
    assert!(
        log.iter().any(|l| l.contains("Connect")),
        "expected Connect button in log: {log:?}"
    );
}
