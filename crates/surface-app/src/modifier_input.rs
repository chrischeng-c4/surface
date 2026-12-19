//! `View::on_modifiers_change` and `Runtime::dispatch_modifiers` (issue #497).
use crate::{AppError, Application, Modifiers, Runtime};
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

#[derive(Default)]
pub(crate) struct State {
    /// The keys of the last `dispatch_modifiers` call.
    held: Modifiers,
    /// The stable ID and bounds of the handler node under the pointer.
    node: Option<(String, Rect)>,
}

impl<A: Application> Runtime<A> {
    /// The host's current modifier keys. Hosts call this on each change.
    /// Returns `true` when a handler sent a message.
    pub fn dispatch_modifiers(&mut self, modifiers: Modifiers) -> Result<bool, AppError> {
        if modifiers == self.modifier_input.held {
            return Ok(false);
        }
        self.modifier_input.held = modifiers;
        let position = self.pointer_position;
        // A lost position is no leave. `PointerLeave` reports that.
        let left = position.is_some() && self.post_modifier_leave(position, true);
        let sent = self.post_modifiers(position);
        if left || sent {
            self.flush()?;
        }
        Ok(left || sent)
    }

    /// Send a leave call if the node under `position` is no longer the last
    /// one. The message is posted, so the caller must flush. It is built
    /// before the event of the caller changes the view. `captured` keeps the
    /// calls on the node of a raw pointer capture.
    pub(crate) fn post_modifier_leave(
        &mut self,
        position: Option<(f32, f32)>,
        captured: bool,
    ) -> bool {
        // Without current layout the node under the pointer is unknown.
        if position.is_some() && (!self.pointer_geometry_current || self.computed.is_none()) {
            return false;
        }
        let next = self
            .modifier_target(position, captured)
            .and_then(|(id, bounds)| Some((self.stable(id)?, bounds)));
        let Some((key, bounds)) = std::mem::replace(&mut self.modifier_input.node, next) else {
            return false;
        };
        if self
            .modifier_input
            .node
            .as_ref()
            .is_some_and(|(next, _)| *next == key)
        {
            return false;
        }
        let message = self.dom.by_id(&key).and_then(|id| {
            let handler = self.bindings.get(&id)?.modifier_input.as_ref()?;
            handler(PointerModifiers {
                position: None,
                bounds,
                modifiers: self.modifier_input.held,
            })
        });
        self.post(message)
    }

    /// The window lost the focus: tell the node under the pointer that no key
    /// is held. The pointer did not move, so this is no leave.
    pub(crate) fn release_modifiers(&mut self) -> Result<bool, AppError> {
        if std::mem::take(&mut self.modifier_input.held).is_empty() {
            return Ok(false);
        }
        let sent = self.post_modifiers(self.pointer_position);
        if sent {
            self.flush()?;
        }
        Ok(sent)
    }

    /// Call the handler of the node under `position` with the held keys.
    /// A rebuild drops the layout until the next frame. Then the node is
    /// the one that the last pointer event found.
    fn post_modifiers(&mut self, position: Option<(f32, f32)>) -> bool {
        if position.is_none() {
            return false;
        }
        let target = if self.computed.is_some() {
            self.modifier_target(position, true)
        } else {
            self.modifier_input
                .node
                .as_ref()
                .and_then(|(key, bounds)| Some((self.dom.by_id(key)?, *bounds)))
                .filter(|(id, _)| {
                    self.in_scope(*id) && self.dom.get(*id).is_ok_and(|node| !node.is_disabled())
                })
        };
        let message = target.and_then(|(id, bounds)| {
            let handler = self.bindings.get(&id)?.modifier_input.as_ref()?;
            handler(PointerModifiers {
                position,
                bounds,
                modifiers: self.modifier_input.held,
            })
        });
        self.post(message)
    }

    fn post(&mut self, message: Option<A::Message>) -> bool {
        let posted = message.is_some();
        if let Some(message) = message {
            self.queue.post(message);
        }
        posted
    }
}
