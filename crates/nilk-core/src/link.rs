//! `Link`: navigation from a tap, as Expo Router's `<Link>`.
//!
//! A link goes to an `href` (a path such as `/notes/3`, or a URL) or to a
//! typed route (`to`). Hrefs are resolved by the navigators above the link:
//! the nearest one whose [`deep_link`](crate::Navigator::deep_link) parser
//! takes the href shows its screen, and an href that no navigator takes but
//! that has a scheme (`https:`, `mailto:`, ...) opens through the
//! `nilk-url-launcher` plugin.
//!
//! By default a link makes its child tappable. With `as_child`, it gives its
//! press to the child instead: a `Button` navigates after its own
//! `on_pressed`, a `GestureDetector` after its own `on_tap`, and any other
//! child is made tappable as a whole. A component child is handled the same
//! way through what it renders.

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::rc::Rc;

use crate::backend::{EventKind, NodeKind, PropValue};
use crate::hooks::use_context;
use crate::layout::LayoutKind;
use crate::navigation::{NavigatorHandle, use_navigator};
use crate::plugin::Channel;
use crate::widget::{
    AnyComponent, Event, Handler, Properties, VComponent, VElement, Widget, component, element,
};

/// How a link changes the stack of the navigator that takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LinkAction {
    /// Shows the screen on top (the default).
    Push,
    /// Swaps the top screen for it.
    Replace,
}

/// Opens an href in one navigator, or answers `false`.
type OpenFn = Rc<dyn Fn(&str, LinkAction) -> bool>;

/// What a navigator gives the links below it: whether it takes an href, and
/// if so it has shown the screen. Each one knows the navigator above it, so
/// an href a nested navigator doesn't know goes up.
#[derive(Clone)]
pub(crate) struct LinkResolver {
    open: OpenFn,
    parent: Option<Rc<LinkResolver>>,
}

impl LinkResolver {
    /// A navigator's resolver: `open` takes an href or answers `false`.
    pub(crate) fn new(
        open: impl Fn(&str, LinkAction) -> bool + 'static,
        parent: Option<Rc<LinkResolver>>,
    ) -> Rc<Self> {
        Rc::new(LinkResolver {
            open: Rc::new(open),
            parent,
        })
    }

    /// Opens `href` in the nearest navigator that takes it.
    fn open(&self, href: &str, action: LinkAction) -> bool {
        (self.open)(href, action)
            || self
                .parent
                .as_ref()
                .is_some_and(|parent| parent.open(href, action))
    }
}

/// The route of a [`NavigatorHandle`] for `action`.
pub(crate) fn go_to<R: Clone + 'static>(nav: NavigatorHandle<R>, route: R, action: LinkAction) {
    match action {
        LinkAction::Push => nav.push(route),
        LinkAction::Replace => nav.replace(route),
    }
}

/// The path of a URL, for deep-link parsers that also take [`Link`] hrefs:
/// `notes://edit/3` and `/edit/3` both give `/edit/3`, and the query and
/// fragment are dropped.
///
/// ```
/// use nilk_core::link_path;
/// assert_eq!(link_path("notes://edit/3"), "/edit/3");
/// assert_eq!(link_path("/edit/3?from=list"), "/edit/3");
/// assert_eq!(link_path("https://nilk.dev/docs"), "/nilk.dev/docs");
/// ```
pub fn link_path(url: &str) -> &str {
    let url = url.split(['?', '#']).next().unwrap_or("");
    match url.find("://") {
        // `scheme://host/rest`: the host is the first part of the path.
        Some(i) => &url[i + 2..],
        None => url,
    }
}

/// A route parameter as one href segment: bytes other than letters, digits
/// and `-._~` become `%XX`. Used by `routes!`.
#[doc(hidden)]
pub fn encode_segment(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// An href segment back as the value: `%XX` decoded. `None` if that isn't
/// UTF-8. Used by `routes!`.
#[doc(hidden)]
pub fn decode_segment(segment: &str) -> Option<String> {
    let bytes = segment.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        match (bytes[i], bytes.get(i + 1), bytes.get(i + 2)) {
            (b'%', Some(&h), Some(&l)) if hex(h).is_some() && hex(l).is_some() => {
                out.push((hex(h)? * 16 + hex(l)?) as u8);
                i += 3;
            }
            (b, _, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

/// Whether `href` names a scheme (`https:`, `mailto:`, `notes:`), as
/// opposed to a path within the app.
fn has_scheme(href: &str) -> bool {
    let Some(colon) = href.find(':') else {
        return false;
    };
    let scheme = &href[..colon];
    scheme
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// Where a [`Link`] goes.
#[derive(Clone)]
enum Target {
    None,
    Href(String),
    /// A typed route: called while the link renders, it finds the route's
    /// navigator and returns what a tap does.
    To(Rc<dyn Fn(LinkAction) -> Rc<dyn Fn()>>),
}

/// A tap that navigates, like Expo Router's `<Link>`.
///
/// ```ignore
/// ui! {
///     Column(children: [
///         // The child becomes tappable.
///         Link(href: "/notes/3", child: Text("Open note 3")),
///         // The Button keeps its own look and press; the link navigates
///         // after its on_pressed.
///         Link(href: "/settings", as_child: true, child: Button(label: "Settings")),
///         // A typed route, checked by the compiler.
///         Link(to: Route::Edit(3), child: Text("Edit")),
///         // No navigator takes it: it opens in the browser
///         // (with nilk-url-launcher).
///         Link(href: "https://nilk.dev", child: Text("Website")),
///     ])
/// }
/// ```
///
/// An `href` is resolved by the navigators above the link: the nearest
/// whose [`deep_link`](crate::Navigator::deep_link) parser returns routes
/// for it shows the last of them. Write parsers on [`link_path`] so the
/// same one takes `/notes/3` from a link and `notes://notes/3` from a deep
/// link. An href that no navigator takes but that has a scheme opens
/// through `nilk-url-launcher`.
pub struct Link {
    target: Target,
    replace: bool,
    as_child: bool,
    child: Option<Widget>,
    key: Option<String>,
}

impl Link {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Link {
            target: Target::None,
            replace: false,
            as_child: false,
            child: None,
            key: None,
        }
    }

    /// Where the link goes: a path such as `/notes/3`, or a URL. See
    /// [`Link`] for how it's resolved.
    pub fn href(mut self, href: impl Into<String>) -> Self {
        self.target = Target::Href(href.into());
        self
    }

    /// Where the link goes, as a typed route of the nearest
    /// [`Navigator`](crate::Navigator) with routes `R`. Needs no parser.
    pub fn to<R: Clone + 'static>(mut self, route: R) -> Self {
        self.target = Target::To(Rc::new(move |action| {
            let nav = use_navigator::<R>();
            let route = route.clone();
            Rc::new(move || go_to(nav, route.clone(), action))
        }));
        self
    }

    /// Swaps the top screen for the link's instead of showing it on top.
    pub fn replace(mut self, replace: bool) -> Self {
        self.replace = replace;
        self
    }

    /// Gives the link's press to the child instead of making the child
    /// tappable (Expo's `asChild`): a `Button` or `GestureDetector` keeps
    /// its own handler and navigates after it.
    pub fn as_child(mut self, as_child: bool) -> Self {
        self.as_child = as_child;
        self
    }

    /// What the link shows.
    pub fn child(mut self, child: impl Into<Widget>) -> Self {
        self.child = Some(child.into());
        self
    }

    /// Key for list diffing.
    pub fn key(mut self, key: impl std::fmt::Display) -> Self {
        self.key = crate::widget::key_string(key);
        self
    }
}

#[doc(hidden)]
#[derive(Clone)]
pub struct LinkProps {
    target: Target,
    action: LinkAction,
    as_child: bool,
    child: Widget,
}

impl Properties for LinkProps {
    fn memo_eq(&self, _: &Self) -> bool {
        // The child is a new widget each time: it is diffed.
        false
    }
}

impl From<Link> for Widget {
    fn from(l: Link) -> Widget {
        component(
            render_link,
            LinkProps {
                target: l.target,
                action: if l.replace {
                    LinkAction::Replace
                } else {
                    LinkAction::Push
                },
                as_child: l.as_child,
                child: l.child.unwrap_or_default(),
            },
        )
        .set_key(l.key)
    }
}

fn render_link(p: LinkProps) -> Widget {
    let go: Rc<dyn Fn()> = match p.target {
        Target::None => {
            log::warn!("Link: no href or to");
            Rc::new(|| {})
        }
        Target::To(make) => make(p.action),
        Target::Href(href) => {
            let resolver = use_context::<Rc<LinkResolver>>();
            let action = p.action;
            Rc::new(move || follow(resolver.as_deref(), &href, action))
        }
    };
    if p.as_child {
        give_press(p.child, go)
    } else {
        tappable(p.child, go)
    }
}

/// Opens `href`: in the nearest navigator that takes it, or else, for a URL
/// with a scheme, through `nilk-url-launcher`.
fn follow(resolver: Option<&LinkResolver>, href: &str, action: LinkAction) {
    if resolver.is_some_and(|r| r.open(href, action)) {
        return;
    }
    let shown = crate::debug::redact_url(href);
    if !has_scheme(href) {
        log::warn!(
            "Link {shown}: no navigator above it takes this href (see Navigator::deep_link)"
        );
        return;
    }
    let launch = Channel::new("nilk.url_launcher").call::<_, bool>("launch", href);
    crate::task::spawn(async move {
        match launch.await {
            Ok(true) => {}
            Ok(false) => log::warn!("Link {shown}: no app on the device opens it"),
            Err(e) => log::warn!(
                "Link {shown}: can't open it ({e}); add nilk-url-launcher to open links outside the app"
            ),
        }
    });
}

/// `child` inside a tappable view that calls `go`.
fn tappable(child: Widget, go: Rc<dyn Fn()>) -> Widget {
    let mut detector = element("GestureDetector", Some(NodeKind::View), LayoutKind::Box);
    detector.listeners.push((EventKind::Tap, handler(None, go)));
    detector.children.push(child);
    Widget::Element(Box::new(detector))
}

/// A handler that calls `first` (the child's own), then `go`.
fn handler(first: Option<Handler>, go: Rc<dyn Fn()>) -> Handler {
    Rc::new(RefCell::new(move |event: &Event| {
        if let Some(first) = &first {
            (first.borrow_mut())(event);
        }
        go();
    }))
}

/// `child` with the link's press: see [`Link::as_child`].
fn give_press(child: Widget, go: Rc<dyn Fn()>) -> Widget {
    match child {
        Widget::Empty => Widget::Empty,
        Widget::Element(mut e) => {
            if press_onto(&mut e, &go) {
                Widget::Element(e)
            } else {
                tappable(Widget::Element(e), go)
            }
        }
        Widget::Component(c) => Widget::Component(VComponent {
            key: c.key,
            component: Rc::new(Slotted {
                inner: c.component,
                go,
            }),
            scope: Default::default(),
        }),
        fragment @ Widget::Fragment(_) => tappable(fragment, go),
    }
}

/// Adds `go` to the press of `e` if it has one: a `Button`'s press (unless
/// it is disabled, which a link doesn't change) or a tap handler. `false`
/// if `e` takes no presses.
fn press_onto(e: &mut VElement, go: &Rc<dyn Fn()>) -> bool {
    let button = e.kind == Some(NodeKind::Button);
    let kind = if button || e.listeners.iter().any(|(k, _)| *k == EventKind::Press) {
        EventKind::Press
    } else if e.listeners.iter().any(|(k, _)| *k == EventKind::Tap) {
        EventKind::Tap
    } else {
        return false;
    };
    let disabled = e
        .props
        .iter()
        .any(|(name, value)| *name == "enabled" && *value == PropValue::Bool(false));
    if button && disabled {
        return true;
    }
    let own = e
        .listeners
        .iter()
        .position(|(k, _)| *k == kind)
        .map(|i| e.listeners.remove(i).1);
    e.listeners.push((kind, handler(own, go.clone())));
    true
}

/// A component child of an `as_child` link: it renders as itself, with the
/// link's press given to what it renders.
struct Slotted {
    inner: Rc<dyn AnyComponent>,
    go: Rc<dyn Fn()>,
}

impl AnyComponent for Slotted {
    fn render(&self) -> Widget {
        give_press(self.inner.render(), self.go.clone())
    }
    fn fn_id(&self) -> TypeId {
        // The child's: changing the child's component remounts it, as it
        // would without the link.
        self.inner.fn_id()
    }
    fn props_eq(&self, _: &dyn AnyComponent) -> bool {
        // The link renders again only when its parent does; the child then
        // gets the link's latest press.
        false
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn props_any(&self) -> &dyn Any {
        self.inner.props_any()
    }
    fn name(&self) -> &'static str {
        self.inner.name()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_paths() {
        assert_eq!(link_path("notes://edit/3"), "/edit/3");
        assert_eq!(link_path("/edit/3"), "/edit/3");
        assert_eq!(link_path("/edit/3?from=list#top"), "/edit/3");
        assert_eq!(link_path("notes://"), "/");
    }

    #[test]
    fn segments_round_trip() {
        for value in ["plain", "a b/c?d#e%f", "émoji ✓", ""] {
            assert_eq!(
                decode_segment(&encode_segment(value)).as_deref(),
                Some(value)
            );
        }
        assert_eq!(encode_segment("a b/c"), "a%20b%2Fc");
        assert_eq!(decode_segment("100%").as_deref(), Some("100%"));
        assert_eq!(decode_segment("%FF"), None);
    }

    #[test]
    fn schemes() {
        assert!(has_scheme("https://nilk.dev"));
        assert!(has_scheme("mailto:hi@nilk.dev"));
        assert!(has_scheme("notes://edit/3"));
        assert!(!has_scheme("/edit/3"));
        assert!(!has_scheme("edit/3"));
        assert!(!has_scheme("/a:b"));
        assert!(!has_scheme("3d:x"));
    }
}
