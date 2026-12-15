//! nilk-local-auth against a mock native side whose answers each test picks.

use nilk::plugin::PluginError;
use nilk::prelude::*;
use nilk_local_auth::{Biometric, Capabilities, Prompt};
use nilk_test::{MockPlatform, TestApp};
use serde::{Deserialize, Serialize};

/// Runs `future` in a task of a test app and returns its output.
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
    out.borrow_mut().take().expect("the task finished")
}

/// What the native side gets for a prompt.
#[derive(Deserialize, Debug, PartialEq)]
struct Sent {
    title: String,
    subtitle: Option<String>,
    allow_device_credential: bool,
    cancel_label: Option<String>,
}

#[test]
fn capabilities_decode_what_the_device_reports() {
    let native = MockPlatform::install();
    /// The map the Kotlin and Swift sides answer with.
    #[derive(Serialize)]
    struct Reported {
        biometrics: Vec<&'static str>,
        enrolled: bool,
        device_credential: bool,
    }
    native.on("nilk.local_auth", "capabilities", |()| {
        Ok(Reported {
            biometrics: vec!["fingerprint", "face"],
            enrolled: true,
            device_credential: true,
        })
    });
    let caps = run(nilk_local_auth::capabilities()).unwrap();
    assert_eq!(
        caps,
        Capabilities {
            biometrics: vec![Biometric::Fingerprint, Biometric::Face],
            enrolled: true,
            device_credential: true,
        }
    );
}

#[test]
fn can_authenticate_falls_back_to_the_device_credential_only_when_allowed() {
    let pin_only = Capabilities {
        biometrics: vec![Biometric::Fingerprint],
        enrolled: false,
        device_credential: true,
    };
    assert!(!pin_only.can_authenticate(&Prompt::new("Unlock")));
    assert!(pin_only.can_authenticate(&Prompt::new("Unlock").allow_device_credential(true)));

    let nothing = Capabilities::default();
    assert!(!nothing.can_authenticate(&Prompt::new("Unlock").allow_device_credential(true)));
}

#[test]
fn the_prompt_is_sent_as_built() {
    let native = MockPlatform::install();
    native.on("nilk.local_auth", "authenticate", |_: Sent| Ok(()));
    let prompt = Prompt::new("Confirm transfer")
        .subtitle("Send ₦15,000 to Ada Okafor")
        .allow_device_credential(true)
        .cancel_label("Not now");
    run(nilk_local_auth::authenticate(prompt)).unwrap();
    assert_eq!(
        native.args::<Sent>("nilk.local_auth", "authenticate"),
        [Sent {
            title: "Confirm transfer".into(),
            subtitle: Some("Send ₦15,000 to Ada Okafor".into()),
            allow_device_credential: true,
            cancel_label: Some("Not now".into()),
        }]
    );
}

#[test]
fn biometrics_only_by_default() {
    let native = MockPlatform::install();
    native.on("nilk.local_auth", "authenticate", |_: Sent| Ok(()));
    run(nilk_local_auth::authenticate(Prompt::new("Unlock"))).unwrap();
    let sent = native.args::<Sent>("nilk.local_auth", "authenticate");
    assert!(!sent[0].allow_device_credential);
    assert_eq!(sent[0].subtitle, None);
    assert_eq!(sent[0].cancel_label, None);
}

#[test]
fn failures_come_back_with_their_codes() {
    for code in [
        nilk_local_auth::CANCELLED,
        nilk_local_auth::NOT_ENROLLED,
        nilk_local_auth::UNAVAILABLE,
        nilk_local_auth::LOCKOUT,
        nilk_local_auth::LOCKOUT_PERMANENT,
        nilk_local_auth::FAILED,
        nilk_local_auth::BUSY,
    ] {
        let native = MockPlatform::install();
        // What the docs show: ignore the prompt, answer with the outcome.
        native.on(
            "nilk.local_auth",
            "authenticate",
            move |_: serde::de::IgnoredAny| Err::<(), _>(PluginError::new(code, "from the device")),
        );
        let err = run(nilk_local_auth::authenticate(Prompt::new("Unlock"))).unwrap_err();
        assert!(err.is(code), "{err}");
    }
}

/// The pattern the docs show: a screen that hides the balance until the
/// user gets through, and stays locked if they cancel.
#[test]
fn an_app_can_gate_a_screen_on_it() {
    #[component]
    fn Balance() -> Widget {
        let unlocked = use_signal(|| false);
        let note = use_signal(String::new);
        let unlock = move |_| {
            let prompt = Prompt::new("Show balance").allow_device_credential(true);
            spawn_then(nilk_local_auth::authenticate(prompt), move |r| match r {
                Ok(()) => unlocked.set(true),
                Err(e) if e.is(nilk_local_auth::CANCELLED) => {}
                Err(e) => note.set(e.code),
            });
        };
        if unlocked() {
            ui! { Text("₦248,500.00") }
        } else {
            ui! {
                Column(children: [
                    Button(label: "Unlock", on_pressed: unlock),
                    Text(note()),
                ])
            }
        }
    }

    // The user cancels: still locked, no error shown.
    let native = MockPlatform::install();
    native.on("nilk.local_auth", "authenticate", |_: Sent| {
        Err::<(), _>(PluginError::new(nilk_local_auth::CANCELLED, "user"))
    });
    let mut app = TestApp::with(|| ui! { Balance() });
    app.press_button("Unlock");
    app.settle();
    assert!(!app.tree().contains("₦248,500.00"));

    // Locked out: the code shows.
    native.on("nilk.local_auth", "authenticate", |_: Sent| {
        Err::<(), _>(PluginError::new(nilk_local_auth::LOCKOUT, "too many tries"))
    });
    app.press_button("Unlock");
    app.settle();
    assert!(app.tree().contains("lockout"));

    // Through: the balance shows.
    native.on("nilk.local_auth", "authenticate", |_: Sent| Ok(()));
    app.press_button("Unlock");
    app.settle();
    assert!(app.tree().contains("₦248,500.00"));
}
