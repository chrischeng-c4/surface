//! Live values: options that a reactive host can change in place.
//!
//! See decision 0006 in `docs/decisions/`.

use std::borrow::Cow;
use std::fmt;
use std::panic::{RefUnwindSafe, UnwindSafe};

use crate::host::Host;
use crate::node::{Element, Node};

// The signals of a browser framework are not `Send`, so `Live` is not `Send`
// there either. A server needs a tree that is.
#[cfg(target_arch = "wasm32")]
use std::rc::Rc as Shared;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc as Shared;

#[cfg(target_arch = "wasm32")]
type Read<T> = dyn Fn() -> T;
#[cfg(not(target_arch = "wasm32"))]
type Read<T> = dyn Fn() -> T + Send + Sync;

/// A function that gives the current value of an option.
///
/// A host reads it again when something that it reads has changed. Two values
/// are equal when they are copies of the same `Live`.
///
/// On native targets it is `Send` and `Sync`. On `wasm32` it is not.
pub struct Live<T> {
    read: Shared<Read<T>>,
}

impl<T> Live<T> {
    /// A value that `read` gives.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new(read: impl Fn() -> T + Send + Sync + 'static) -> Self {
        Self {
            read: Shared::new(read),
        }
    }

    /// A value that `read` gives.
    #[cfg(target_arch = "wasm32")]
    pub fn new(read: impl Fn() -> T + 'static) -> Self {
        Self {
            read: Shared::new(read),
        }
    }

    /// A value that never changes, such as the snapshot of a signal on a
    /// server.
    pub fn fixed(value: T) -> Self
    where
        T: Clone + Send + Sync + 'static,
    {
        Self::new(move || value.clone())
    }

    /// The value now.
    pub fn get(&self) -> T {
        (self.read)()
    }
}

impl<T: 'static> Live<T> {
    pub(crate) fn map<U: 'static>(&self, map: impl Fn(T) -> U + Send + Sync + 'static) -> Live<U> {
        let source = self.clone();
        Live::new(move || map(source.get()))
    }
}

impl<T> Clone for Live<T> {
    fn clone(&self) -> Self {
        Self {
            read: Shared::clone(&self.read),
        }
    }
}

impl<T> PartialEq for Live<T> {
    fn eq(&self, other: &Self) -> bool {
        Shared::ptr_eq(&self.read, &other.read)
    }
}

impl<T> Eq for Live<T> {}

impl<T> fmt::Debug for Live<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Live").finish_non_exhaustive()
    }
}

// The options and trees of this crate were unwind safe before they could hold
// a function. Both traits are only a hint, and `Live` itself has no state.
impl<T> UnwindSafe for Live<T> {}
impl<T> RefUnwindSafe for Live<T> {}

/// One thing of an element that follows a [`Live`] value.
///
/// The element that comes with it already holds the first value. Text is raw:
/// a host that writes HTML must escape it.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ElementBinding {
    /// An attribute with this text, or no attribute for `None`.
    Attribute {
        name: &'static str,
        value: Live<Option<String>>,
    },
    /// A flag. `aria-*` and `data-*` attributes get the text `true` or `false`.
    /// Any other attribute is present or absent.
    Flag { name: &'static str, on: Live<bool> },
    /// One class, present or absent. Keep the other classes: the script of the
    /// page adds some too.
    Class { name: &'static str, on: Live<bool> },
    /// The DOM property `value`, also of a `<textarea>`. A browser ignores the
    /// attribute after the user edited the control.
    ///
    /// Do not write it to HTML: it can be a password.
    Value(Live<String>),
    /// The DOM property `checked`. A browser ignores the attribute after the
    /// user changed the control.
    Checked(Live<bool>),
}

/// The value of an option now: the live one, or else the fixed one.
pub(crate) fn first<T>(live: Option<&Live<T>>, fixed: T) -> T {
    live.map_or(fixed, Live::get)
}

/// The bindings of one element, while a builder makes it.
#[derive(Default)]
pub(crate) struct Bindings(Vec<ElementBinding>);

impl Bindings {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn attribute(&mut self, name: &'static str, value: Live<Option<String>>) {
        self.0.push(ElementBinding::Attribute { name, value });
    }

    #[inline(never)]
    pub(crate) fn flag(&mut self, name: &'static str, on: Option<&Live<bool>>) {
        if let Some(on) = on.cloned() {
            self.0.push(ElementBinding::Flag { name, on });
        }
    }

    // `class` here, `flag` above and `value` below are not inlined, to keep a
    // page with a text field small (issue 619).
    #[inline(never)]
    pub(crate) fn class(&mut self, name: &'static str, on: Option<&Live<bool>>) {
        if let Some(on) = on.cloned() {
            self.0.push(ElementBinding::Class { name, on });
        }
    }

    /// A link that can be disabled: it then has no `href`.
    pub(crate) fn link(&mut self, href: &str, disabled: Option<&Live<bool>>) {
        if let Some(disabled) = disabled {
            let href = href.to_owned();
            self.attribute(
                "href",
                disabled.map(move |off| (!off).then(|| href.clone())),
            );
            self.attribute("role", disabled.map(|off| off.then(|| "link".to_owned())));
            self.flag("aria-disabled", Some(disabled));
        }
    }

    #[inline(never)]
    pub(crate) fn value(&mut self, value: Option<&Live<String>>) {
        self.0.extend(value.cloned().map(ElementBinding::Value));
    }

    pub(crate) fn checked(&mut self, on: Option<&Live<bool>>) {
        self.0.extend(on.cloned().map(ElementBinding::Checked));
    }

    /// The finished element. Only one with a binding goes to the host.
    pub(crate) fn bind<H: Host>(self, element: Element<H>) -> Node<H> {
        if self.0.is_empty() {
            element.into_node()
        } else {
            H::bind_element(element, self.0)
        }
    }
}

/// The options that decide the support line of a control.
pub(crate) struct SupportOptions<'a> {
    pub disabled: bool,
    pub live_disabled: Option<&'a Live<bool>>,
    pub error: Option<Cow<'a, str>>,
    pub live_error: Option<&'a Live<Option<String>>>,
    pub supporting_text: Option<&'a str>,
    pub live_supporting_text: Option<&'a Live<Option<String>>>,
}

/// The support line of a control: its error, or else its supporting text.
pub(crate) struct Support<'a> {
    /// The first text. `None` for no text.
    pub text: Option<Cow<'a, str>>,
    /// Whether the first text is an error.
    pub has_error: bool,
    /// Whether the text is an error. `None` when it cannot change.
    pub live_error: Option<Live<bool>>,
    live_text: Option<Live<Option<String>>>,
}

fn active_error<T: AsRef<str>>(disabled: bool, error: Option<T>) -> Option<T> {
    // Disabled controls show no error and are never invalid.
    error.filter(|text| !disabled && !text.as_ref().trim().is_empty())
}

fn shown_text<T: AsRef<str>>(text: Option<T>) -> Option<T> {
    text.filter(|text| !text.as_ref().is_empty())
}

impl<'a> SupportOptions<'a> {
    pub(crate) fn resolve(self) -> Support<'a> {
        let disabled = first(self.live_disabled, self.disabled);
        let error = match self.live_error {
            Some(live) => live.get().map(Cow::Owned),
            None => self.error.clone(),
        };
        let supporting = match self.live_supporting_text {
            Some(live) => live.get().map(Cow::Owned),
            None => self.supporting_text.map(Cow::Borrowed),
        };
        let error = active_error(disabled, error);
        let has_error = error.is_some();
        let text = error.or_else(|| shown_text(supporting));

        // `disabled` alone changes the line only when there is an error to hide.
        let hides_error =
            self.live_disabled.is_some() && active_error(false, self.error.as_deref()).is_some();
        let live_error = (self.live_error.is_some() || hides_error).then(|| {
            let (fixed_disabled, disabled) = (self.disabled, self.live_disabled.cloned());
            let (fixed_error, error) = (
                self.error.as_deref().map(str::to_owned),
                self.live_error.cloned(),
            );
            Live::new(move || {
                active_error(
                    first(disabled.as_ref(), fixed_disabled),
                    match &error {
                        Some(live) => live.get(),
                        None => fixed_error.clone(),
                    },
                )
            })
        });
        let live_text = (live_error.is_some() || self.live_supporting_text.is_some()).then(|| {
            let (live_error, fixed_error) = (
                live_error.clone(),
                has_error
                    .then(|| text.as_deref().map(str::to_owned))
                    .flatten(),
            );
            let (fixed, live) = (
                self.supporting_text.map(str::to_owned),
                self.live_supporting_text.cloned(),
            );
            Live::new(move || {
                let error = match &live_error {
                    Some(live) => live.get(),
                    None => fixed_error.clone(),
                };
                error.or_else(|| {
                    shown_text(match &live {
                        Some(live) => live.get(),
                        None => fixed.clone(),
                    })
                })
            })
        });
        Support {
            text,
            has_error,
            live_error: live_error.map(|live| live.map(|error| error.is_some())),
            live_text,
        }
    }
}

impl Support<'_> {
    /// Whether the control has a support line, shown or `hidden`.
    pub(crate) fn has_line(&self) -> bool {
        self.text.is_some() || self.live_text.is_some()
    }

    fn live_hidden(&self) -> Option<Live<bool>> {
        self.live_text
            .as_ref()
            .map(|live| live.map(|text| text.is_none()))
    }

    /// The line itself: `<p id class>`.
    pub(crate) fn line<H: Host>(&self, id: String, class: &'static str) -> Node<H> {
        let mut line = Element::new("p").attr("id", id).attr("class", class);
        if let Some(live) = &self.live_text {
            line.push_child(H::bind_text(live.map(Option::unwrap_or_default)));
        } else if let Some(text) = &self.text {
            line.push_child(Node::text(text.clone().into_owned()));
        }
        self.hide(line)
    }

    /// `element` is `hidden` as long as the line has no text.
    pub(crate) fn hide<H: Host>(&self, mut element: Element<H>) -> Node<H> {
        if self.text.is_none() {
            element.push_flag("hidden", true);
        }
        let mut bindings = Bindings::new();
        bindings.flag("hidden", self.live_hidden().as_ref());
        bindings.bind(element)
    }
}
