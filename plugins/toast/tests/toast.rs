//! nilk-toast against a mock native side.

use nilk::prelude::*;
use nilk_test::{MockPlatform, TestApp};
use serde::Deserialize;

/// A toast as the native side receives it.
#[derive(Deserialize, Debug, PartialEq)]
struct NativeToast {
    message: String,
    duration_secs: u32,
    action_label: Option<String>,
    action_id: Option<u64>,
}

fn run<T: Send + 'static>(future: impl std::future::Future<Output = T> + Send + 'static) -> T {
    let out = std::rc::Rc::new(std::cell::RefCell::new(None));
    let o = out.clone();
    let future = std::cell::Cell::new(Some(future));
    let mut app = TestApp::with(move || {
        let o = o.clone();
        if let Some(f) = future.take() {
            use_hook(move || spawn_then(f, move |v| *o.borrow_mut() = Some(v)));
        }
        ui! { Text("x") }
    });
    app.settle();
    drop(app);
    out.borrow_mut().take().expect("task finished")
}

#[test]
fn show_simple_message() {
    let native = MockPlatform::install();
    native.on("nilk.toast", "show", |_: NativeToast| Ok(()));
    run(nilk_toast::show("Copied")).unwrap();
    let sent = native.args::<NativeToast>("nilk.toast", "show");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].message, "Copied");
    assert_eq!(sent[0].duration_secs, 3);
    assert_eq!(sent[0].action_label, None);
}

#[test]
fn show_with_custom_duration() {
    let native = MockPlatform::install();
    native.on("nilk.toast", "show", |_: NativeToast| Ok(()));
    use nilk_toast::Toast;
    run(nilk_toast::show(Toast::new("Saved").duration_secs(5))).unwrap();
    let sent = native.args::<NativeToast>("nilk.toast", "show");
    assert_eq!(sent[0].duration_secs, 5);
}

#[test]
fn show_with_action_includes_label_and_id() {
    let native = MockPlatform::install();
    native.on("nilk.toast", "show", |_: NativeToast| Ok(()));
    use nilk_toast::Toast;
    run(nilk_toast::show(
        Toast::new("Message deleted").action("Undo", || {}),
    ))
    .unwrap();
    let sent = native.args::<NativeToast>("nilk.toast", "show");
    assert_eq!(sent[0].action_label.as_deref(), Some("Undo"));
    assert!(sent[0].action_id.is_some());
}

#[test]
fn dismiss_calls_native() {
    let native = MockPlatform::install();
    native.on("nilk.toast", "dismiss", |()| Ok(()));
    run(nilk_toast::dismiss()).unwrap();
    assert!(!native.args::<()>("nilk.toast", "dismiss").is_empty());
}

#[component]
fn ToastView() -> Widget {
    let toast = nilk_toast::use_toast();
    use_hook(move || {
        toast.show("Hello from hook");
    });
    ui! { Text("ready") }
}

#[test]
fn use_toast_hook_sends_message() {
    let native = MockPlatform::install();
    native.on("nilk.toast", "show", |_: NativeToast| Ok(()));
    native.on("nilk.toast", "action_tapped", |()| Ok(0u64));
    let mut app = TestApp::with(|| ui! { ToastView() });
    app.settle();
    let sent = native.args::<NativeToast>("nilk.toast", "show");
    assert!(
        sent.iter().any(|t| t.message == "Hello from hook"),
        "expected toast in {sent:?}"
    );
}
