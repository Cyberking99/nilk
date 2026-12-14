//! A mock of the native side of plugins.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use nilk_core::plugin::{self, Hub, Native, PluginError, Request};
use serde::Serialize;
use serde::de::DeserializeOwned;

type Handler = Box<dyn Fn(&[u8]) -> Result<Vec<u8>, PluginError> + Send + Sync>;
/// Held calls, oldest first: id and arguments.
type HeldQueue = VecDeque<(u64, Vec<u8>)>;

#[derive(Default)]
struct State {
    handlers: Mutex<HashMap<(String, String), Handler>>,
    calls: Mutex<Vec<(String, String, Vec<u8>)>>,
    listening: Mutex<BTreeSet<(String, String)>>,
    /// Held methods, each with its calls not handed out by [`Held::next`]
    /// yet.
    held: Mutex<HashMap<(String, String), HeldQueue>>,
    /// Held calls the test hasn't answered yet.
    unanswered: Mutex<BTreeSet<u64>>,
}

struct MockNative(Arc<State>);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Native for MockNative {
    fn call(&self, hub: &Arc<Hub>, request: Request) {
        let Request {
            channel,
            method,
            id,
            args,
        } = request;
        if method == "_listen" || method == "_cancel" {
            let event: String = plugin::decode(&args).unwrap_or_default();
            let mut listening = lock(&self.0.listening);
            if method == "_listen" {
                listening.insert((channel, event));
            } else {
                listening.remove(&(channel, event));
            }
            return;
        }
        lock(&self.0.calls).push((channel.clone(), method.clone(), args.clone()));
        if let Some(queue) = lock(&self.0.held).get_mut(&(channel.clone(), method.clone())) {
            queue.push_back((id, args));
            lock(&self.0.unanswered).insert(id);
            return;
        }
        let result = match lock(&self.0.handlers).get(&(channel.clone(), method.clone())) {
            Some(handler) => handler(&args),
            None => Err(PluginError::new(
                PluginError::UNIMPLEMENTED,
                format!("the mock has no {channel}.{method}"),
            )),
        };
        hub.reply(id, result);
    }
}

thread_local! {
    /// The mock installed on this thread, for [`held_waiting`].
    static CURRENT: RefCell<Option<(Arc<State>, Arc<Hub>)>> = const { RefCell::new(None) };
}

/// How many held calls, not answered yet, Rust still waits for: the tasks
/// waiting for them don't finish until the test answers.
pub(crate) fn held_waiting() -> usize {
    CURRENT.with_borrow(|current| {
        current.as_ref().map_or(0, |(state, hub)| {
            lock(&state.unanswered)
                .iter()
                .filter(|&&id| hub.awaits(id))
                .count()
        })
    })
}

/// Stands in for the native side of plugins in tests: answers calls with
/// the handlers given to [`on`](Self::on) (or holds them for the test to
/// answer later: [`hold`](Self::hold)), records them, and sends events.
/// Calls made on this thread, and by the tasks it spawns, reach it, until
/// it is dropped. Methods without a handler fail with `unimplemented`.
///
/// ```ignore
/// let native = MockPlatform::install();
/// native.on("nilk.battery", "level", |()| Ok(0.5));
/// ```
pub struct MockPlatform {
    hub: Arc<Hub>,
    state: Arc<State>,
}

impl MockPlatform {
    pub fn install() -> MockPlatform {
        let state = Arc::new(State::default());
        let hub = Hub::new(MockNative(state.clone()));
        plugin::set_thread_hub(Some(hub.clone()));
        CURRENT.set(Some((state.clone(), hub.clone())));
        MockPlatform { hub, state }
    }

    /// Answers `channel`.`method` with `f`, called on the thread that makes
    /// the call, with the decoded arguments.
    pub fn on<A, R>(
        &self,
        channel: &str,
        method: &str,
        f: impl Fn(A) -> Result<R, PluginError> + Send + Sync + 'static,
    ) -> &Self
    where
        A: DeserializeOwned,
        R: Serialize,
    {
        let handler: Handler = Box::new(move |args| plugin::encode(&f(plugin::decode(args)?)?));
        lock(&self.state.handlers).insert((channel.to_owned(), method.to_owned()), handler);
        self
    }

    /// Holds the calls to `channel`.`method` instead of answering them (in
    /// place of a handler from [`on`](Self::on)), so a test can check the
    /// app while they are in flight, then answer them, in any order, through
    /// the [`Held`] it returns.
    ///
    /// ```ignore
    /// let fetches = native.hold("nilk.http", "fetch");
    /// app.press_button("Load");
    /// assert!(app.tree().contains("Loading"));
    /// fetches.next().reply(Ok(response));
    /// app.settle();
    /// ```
    pub fn hold(&self, channel: &str, method: &str) -> Held {
        let key = (channel.to_owned(), method.to_owned());
        lock(&self.state.held).entry(key.clone()).or_default();
        Held {
            state: self.state.clone(),
            hub: self.hub.clone(),
            key,
        }
    }

    /// Sends event `event` of `channel` with `value`, as native code would.
    /// Listeners get it on the next flush (`TestApp::settle`).
    pub fn emit<T: Serialize>(&self, channel: &str, event: &str, value: &T) {
        let bytes = plugin::encode(value).expect("event value encodes");
        self.hub.emit(channel, event, bytes);
    }

    /// The methods called so far, as `channel.method`, in order.
    pub fn calls(&self) -> Vec<String> {
        lock(&self.state.calls)
            .iter()
            .map(|(c, m, _)| format!("{c}.{m}"))
            .collect()
    }

    /// The arguments of each call to `channel`.`method`, in order.
    pub fn args<A: DeserializeOwned>(&self, channel: &str, method: &str) -> Vec<A> {
        lock(&self.state.calls)
            .iter()
            .filter(|(c, m, _)| c == channel && m == method)
            .map(|(_, _, a)| plugin::decode(a).expect("arguments decode"))
            .collect()
    }

    /// Whether Rust listens to event `event` of `channel`.
    pub fn listening(&self, channel: &str, event: &str) -> bool {
        lock(&self.state.listening).contains(&(channel.to_owned(), event.to_owned()))
    }
}

impl Drop for MockPlatform {
    fn drop(&mut self) {
        plugin::set_thread_hub(None);
        CURRENT.set(None);
    }
}

/// The calls to a method held by [`MockPlatform::hold`], in the order they
/// were made.
pub struct Held {
    state: Arc<State>,
    hub: Arc<Hub>,
    key: (String, String),
}

impl Held {
    /// How many calls wait to be handed out by [`next`](Self::next).
    pub fn len(&self) -> usize {
        lock(&self.state.held)
            .get(&self.key)
            .map_or(0, VecDeque::len)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The oldest call not handed out yet. Take several to answer them in
    /// another order.
    ///
    /// # Panics
    /// When there is none.
    pub fn next(&self) -> HeldCall {
        let (id, args) = lock(&self.state.held)
            .get_mut(&self.key)
            .and_then(VecDeque::pop_front)
            .unwrap_or_else(|| panic!("no held call to {}.{}", self.key.0, self.key.1));
        HeldCall {
            state: self.state.clone(),
            hub: self.hub.clone(),
            id,
            args,
        }
    }
}

/// A call held by [`MockPlatform::hold`], from [`Held::next`]. Answer it
/// with [`reply`](Self::reply) or [`fail`](Self::fail); results reach the
/// app at the next [`TestApp::settle`](crate::TestApp::settle).
pub struct HeldCall {
    state: Arc<State>,
    hub: Arc<Hub>,
    id: u64,
    args: Vec<u8>,
}

impl HeldCall {
    /// The call's arguments.
    pub fn args<A: DeserializeOwned>(&self) -> A {
        plugin::decode(&self.args).expect("arguments decode")
    }

    /// Whether Rust still waits for the answer: `false` once the task that
    /// made the call was cancelled, when its component unmounted, say.
    pub fn awaited(&self) -> bool {
        self.hub.awaits(self.id)
    }

    /// Answers the call, as native code would.
    pub fn reply<R: Serialize>(self, result: Result<R, PluginError>) {
        lock(&self.state.unanswered).remove(&self.id);
        self.hub
            .reply(self.id, result.and_then(|r| plugin::encode(&r)));
    }

    /// Fails the call with `error`.
    pub fn fail(self, error: PluginError) {
        self.reply::<()>(Err(error));
    }
}
