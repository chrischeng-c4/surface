//! Bind native composition to the field that owns the platform IME session.
use surface_app::{Event, ImeEvent};
use winit::event::Ime;

#[derive(Default)]
pub(crate) struct ImeSession {
    target: Option<String>,
    owner: Option<String>,
    awaiting_switch_enable: bool,
    area: CursorArea,
}

impl ImeSession {
    /// Restart the OS session when focus changes between editable fields.
    /// Some hosts only send `Enabled` once per OS session, not once per field.
    /// When focusing from `None` (initial focus or window reactivation after
    /// blur), bind `owner` immediately because macOS `winit` does not reliably
    /// re-emit `Ime::Enabled` on window reactivation.
    pub(crate) fn focus(&mut self, target: Option<String>) -> Vec<bool> {
        if self.target == target {
            return Vec::new();
        }
        let mut allowed = Vec::with_capacity(2);
        let switching = self.target.is_some() && target.is_some();
        if self.target.is_some() {
            allowed.push(false);
        }
        if target.is_some() {
            allowed.push(true);
        }
        self.target = target;
        // Input is switched off or on, and a platform can drop the area then.
        self.area.forget();
        if switching {
            self.owner = None;
            self.awaiting_switch_enable = true;
        } else {
            self.owner.clone_from(&self.target);
            self.awaiting_switch_enable = false;
        }
        allowed
    }

    /// Call `send` when the window needs this cursor area.
    pub(crate) fn cursor_area(&mut self, area: [f32; 4], scale: f64, send: impl FnOnce([f32; 4])) {
        self.area.update(area, scale, send);
    }

    pub(crate) fn event(&mut self, event: Ime) -> Option<Event> {
        let event = match event {
            Ime::Enabled => {
                self.awaiting_switch_enable = false;
                self.owner.clone_from(&self.target);
                // A new input context on the platform has no area yet.
                self.area.forget();
                return None;
            }
            Ime::Disabled => {
                return self.owner.take().map(|id| Event::ImeFor {
                    id,
                    event: ImeEvent::Cancel,
                });
            }
            Ime::Preedit(text, selection) => ImeEvent::Preedit { text, selection },
            Ime::Commit(text) => ImeEvent::Commit(text),
        };
        if self.awaiting_switch_enable {
            return None;
        }
        self.owner.as_ref().map(|id| Event::ImeFor {
            id: id.clone(),
            event,
        })
    }
}

/// The IME cursor area the window has. Sending it is a call into the OS, so
/// an unchanged area is not sent again.
#[derive(Default)]
pub(crate) struct CursorArea(Option<([f32; 4], f64)>);

impl CursorArea {
    /// Call `send` when the area or the window scale changed.
    pub(crate) fn update(&mut self, area: [f32; 4], scale: f64, send: impl FnOnce([f32; 4])) {
        if self.0 != Some((area, scale)) {
            self.0 = Some((area, scale));
            send(area);
        }
    }

    /// The next area is sent even when it is the same.
    pub(crate) fn forget(&mut self) {
        self.0 = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_switch_discards_old_composition_and_starts_a_new_session() {
        let mut session = ImeSession::default();
        assert_eq!(session.focus(Some("first".into())), [true]);
        session.event(Ime::Enabled);
        assert!(
            matches!(session.event(Ime::Preedit("ㄓ".into(), Some((3, 3)))),
            Some(Event::ImeFor { id, .. }) if id == "first")
        );

        assert_eq!(session.focus(Some("second".into())), [false, true]);
        assert!(session.event(Ime::Commit("中".into())).is_none());
        assert!(session.event(Ime::Disabled).is_none());
        session.event(Ime::Enabled);
        assert!(matches!(session.event(Ime::Commit("文".into())),
            Some(Event::ImeFor { id, event: ImeEvent::Commit(text) })
                if id == "second" && text == "文"));
    }

    #[test]
    fn blur_drops_late_commits_and_unchanged_focus_keeps_composition() {
        let mut session = ImeSession::default();
        session.focus(Some("name".into()));
        session.event(Ime::Enabled);
        assert!(session.focus(Some("name".into())).is_empty());
        assert!(session.event(Ime::Preedit("ㄨ".into(), None)).is_some());
        assert_eq!(session.focus(None), [false]);
        assert!(session.event(Ime::Commit("文".into())).is_none());
        session.event(Ime::Enabled);
        assert!(session.event(Ime::Commit("文".into())).is_none());
    }

    #[test]
    fn reactivation_after_blur_accepts_ime_without_enabled_event() {
        let mut session = ImeSession::default();
        assert_eq!(session.focus(Some("term".into())), [true]);
        assert_eq!(session.focus(None), [false]);
        assert_eq!(session.focus(Some("term".into())), [true]);

        assert!(matches!(
            session.event(Ime::Preedit("ㄓ".into(), Some((0, 3)))),
            Some(Event::ImeFor {
                id,
                event: ImeEvent::Preedit {
                    text,
                    selection: Some((0, 3)),
                },
            }) if id == "term" && text == "ㄓ"
        ));
        assert!(matches!(
            session.event(Ime::Commit("中".into())),
            Some(Event::ImeFor {
                id,
                event: ImeEvent::Commit(text),
            }) if id == "term" && text == "中"
        ));
    }

    #[test]
    fn an_unchanged_cursor_area_is_sent_once_and_a_moved_caret_again() {
        let mut area = CursorArea::default();
        let mut sent = Vec::new();
        let mut update = |area: &mut CursorArea, caret, scale| {
            area.update(caret, scale, |caret| sent.push((caret, scale)));
        };
        let first = [10., 20., 1., 16.];
        let moved = [18., 20., 1., 16.];
        update(&mut area, first, 2.);
        update(&mut area, first, 2.);
        update(&mut area, moved, 2.);
        update(&mut area, moved, 2.);
        // A new window scale moves the area in physical pixels.
        update(&mut area, moved, 1.);
        area.forget();
        update(&mut area, moved, 1.);
        assert_eq!(sent, [(first, 2.), (moved, 2.), (moved, 1.), (moved, 1.)]);
    }

    #[test]
    fn a_focus_change_a_new_context_or_a_new_window_sends_the_area_again() {
        let area = [10., 20., 1., 16.];
        let sends = |session: &mut ImeSession| {
            let mut sent = false;
            session.cursor_area(area, 2., |_| sent = true);
            sent
        };
        let mut session = ImeSession::default();
        session.focus(Some("first".into()));
        assert!(sends(&mut session));
        session.focus(Some("first".into()));
        assert!(!sends(&mut session), "the same field keeps the area");
        session.focus(Some("second".into()));
        assert!(sends(&mut session), "another field");
        session.focus(None);
        session.focus(Some("second".into()));
        assert!(sends(&mut session), "after a blur");
        session.event(Ime::Enabled);
        assert!(sends(&mut session), "a new input context");
        // Each window has its own session.
        assert!(sends(&mut ImeSession::default()), "a new window");
    }
}
