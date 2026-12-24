//! Host abstraction decoupling component trees from concrete rendering targets.

use std::convert::Infallible;

use crate::live::{ElementBinding, Live};
use crate::node::{Element, Node};

/// The program or framework that receives a rendered component tree.
///
/// Use [`Plain`] for standalone server-side HTML rendering. Frameworks such as
/// `weave-surface` implement `Host` with their own view slot and event handler
/// types without adding any dependency from Surface to the framework.
///
/// A reactive framework also overrides [`Host::bind_element`] and
/// [`Host::bind_text`], so that a component follows its signals in place. Any
/// other host keeps the defaults and writes the first values.
pub trait Host {
    /// Content supplied by the caller, such as a card body or action list.
    type Slot;
    /// Event handler attached to an element in the tree.
    type Handler;

    /// Receives an element that has at least one live part.
    ///
    /// `element` already holds the first values. The default keeps them.
    fn bind_element(element: Element<Self>, bindings: Vec<ElementBinding>) -> Node<Self>
    where
        Self: Sized,
    {
        drop(bindings);
        Node::Element(element)
    }

    /// Receives a live text, the only child of its element.
    ///
    /// The default writes the first text.
    fn bind_text(text: Live<String>) -> Node<Self>
    where
        Self: Sized,
    {
        Node::text(text.get())
    }
}

/// Standalone host for pure HTML rendering with no runtime event handlers.
///
/// Because `Handler` is [`Infallible`], callers cannot construct a `Command`
/// action under `Plain`. The action `Script` writes a `type="button"` with no
/// handler.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Plain;

impl Host for Plain {
    type Slot = Vec<Node<Plain>>;
    type Handler = Infallible;
}
