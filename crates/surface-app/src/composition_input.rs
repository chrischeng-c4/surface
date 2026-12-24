//! `View::on_composition` (issue #600): tell the application the text that an
//! input method composes, and once when the composition ends.
//!
//! A text or a range is reported only for an event of the input. An end is
//! reported wherever the composition can end, also in a rebuild. So an answer
//! of the application can cause one end and never a new report, and there is
//! no loop. See "Composed text" in `docs/text-input.md`.
use crate::{AppError, Application, Composition, Runtime};
use std::rc::Rc;

pub(crate) type CompositionHandler<M> = Rc<dyn Fn(Option<Composition>) -> M>;

/// The composition that the application knows of.
struct Reported<M> {
    id: String,
    composition: Composition,
    /// The handler of the last view that had one.
    handler: CompositionHandler<M>,
}

pub(crate) struct State<M> {
    reported: Option<Reported<M>>,
    /// An end is in the queue, and no flush has started since.
    unsent: bool,
}

impl<M> Default for State<M> {
    fn default() -> Self {
        Self {
            reported: None,
            unsent: false,
        }
    }
}

impl<A: Application> Runtime<A> {
    /// The composed text of the field `id`. An empty preedit has none: the
    /// commit follows, or the user has deleted the text.
    fn composed_text(&self, id: &str) -> Option<&Composition> {
        self.editors
            .get(id)?
            .composition()
            .filter(|composition| !composition.text.is_empty())
    }

    fn composition_handler(&self, id: &str) -> Option<CompositionHandler<A::Message>> {
        let node = self.dom.by_id(id)?;
        self.bindings.get(&node)?.composition.clone()
    }

    /// The focused field handled an event. Post what changed. The caller
    /// flushes, so that a commit and its end share one rebuild.
    pub(crate) fn post_composition(&mut self) {
        self.post_composition_end();
        let Some(id) = self.focused.as_deref() else {
            return;
        };
        let Some(composition) = self.composed_text(id) else {
            return;
        };
        if self
            .composition_input
            .reported
            .as_ref()
            .is_some_and(|reported| reported.composition == *composition)
        {
            return;
        }
        let Some(handler) = self.composition_handler(id) else {
            return;
        };
        let (id, composition) = (id.to_owned(), composition.clone());
        self.post_composition_message(handler(Some(composition.clone())));
        self.composition_input.reported = Some(Reported {
            id,
            composition,
            handler,
        });
    }

    /// Post the end if the reported composition is over: its text is gone, or
    /// its field is gone or lost the focus.
    pub(crate) fn post_composition_end(&mut self) {
        let Some(reported) = &self.composition_input.reported else {
            return;
        };
        if self.focused.as_deref() == Some(reported.id.as_str())
            && self.composed_text(&reported.id).is_some()
        {
            return;
        }
        let handler = self
            .composition_handler(&reported.id)
            .unwrap_or_else(|| reported.handler.clone());
        self.composition_input.reported = None;
        self.post_composition_message(handler(None));
    }

    fn post_composition_message(&mut self, message: A::Message) {
        self.queue.post(message);
        self.composition_input.unsent = true;
        #[cfg(feature = "devtools")]
        self.trace_no_source();
    }

    /// The next view replaces the bindings and can drop the field.
    pub(crate) fn keep_composition_handler(&mut self) {
        let handler = self
            .composition_input
            .reported
            .as_ref()
            .and_then(|reported| self.composition_handler(&reported.id));
        if let (Some(handler), Some(reported)) = (handler, &mut self.composition_input.reported) {
            reported.handler = handler;
        }
    }

    /// A flush starts. It runs what is in the queue now.
    pub(crate) fn composition_sent(&mut self) {
        self.composition_input.unsent = false;
    }

    /// Run a posted message that no flush has run yet. Returns whether there
    /// was one.
    pub(crate) fn send_composition(&mut self) -> Result<bool, AppError> {
        let unsent = self.composition_input.unsent;
        if unsent {
            self.flush()?;
        }
        Ok(unsent)
    }

    /// The input is handled. An end that it caused needs a frame, also when
    /// the input did nothing else.
    pub(crate) fn with_composition_sent(
        &mut self,
        result: Result<bool, AppError>,
    ) -> Result<bool, AppError> {
        let sent = self.send_composition();
        Ok(result? | sent?)
    }
}
