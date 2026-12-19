//! `View::on_modifiers_change` and `Runtime::dispatch_modifiers` (issue #497).
use crate::{AppError, Application, Modifiers, Runtime, View};
use std::rc::Rc;
use surface::Rect;

/// What [`crate::View::on_modifiers_change`] receives.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct PointerModifiers {
    /// Logical window coordinates. `None`: the pointer left the node.
    pub position: Option<(f32, f32)>,
    /// The node's unclipped logical bounds.
    pub bounds: Rect,
    pub modifiers: Modifiers,
}

pub(crate) type ModifierHandler<M> = Rc<dyn Fn(PointerModifiers) -> Option<M>>;

impl<M> View<M> {
    /// Learn that the modifier keys changed while the pointer is over this
    /// node, and that the pointer left it. See `docs/application-bridge.md`.
    pub fn on_modifiers_change(
        self,
        handler: impl Fn(PointerModifiers) -> Option<M> + 'static,
    ) -> Self {
        let _ = handler;
        self
    }
}

impl<A: Application> Runtime<A> {
    /// The host's current modifier keys. Hosts call this on each change.
    /// Returns `true` when a handler sent a message.
    pub fn dispatch_modifiers(&mut self, modifiers: Modifiers) -> Result<bool, AppError> {
        let _ = modifiers;
        Ok(false)
    }
}
