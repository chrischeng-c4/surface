//! Frames in flight. The window thread skips a frame instead of waiting for a
//! late GPU (issue 585). See "When the GPU is late" in
//! `docs/architecture.md`.
use std::time::Duration;

/// What the gate needs from the GPU. Neither call may wait for it.
pub(crate) trait FrameGpu {
    /// Run the callbacks of finished work.
    fn poll(&mut self);
    /// Call `done` once, when the work submitted so far is done.
    fn on_work_done(&mut self, done: Box<dyn FnOnce() + Send>);
}

pub(crate) struct FrameGate {}

impl FrameGate {
    /// `wake` asks for a redraw. It runs when a frame finishes after one was
    /// skipped.
    pub(crate) fn new(_wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self {}
    }

    /// True when a frame may be drawn now. `configure` says that the surface
    /// must be configured first, which needs an idle GPU.
    pub(crate) fn admit(&self, gpu: &mut impl FrameGpu, _configure: bool) -> bool {
        gpu.poll();
        true
    }

    /// Count the frame that was just submitted.
    pub(crate) fn submitted(&self, _gpu: &mut impl FrameGpu) {}

    /// While a frame is skipped, run finished callbacks and return how long
    /// the event loop may sleep before the next look.
    pub(crate) fn poll_skipped(&self, _gpu: &mut impl FrameGpu) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{FrameGate, FrameGpu};
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };
    use surface::{Node, Role, TextMeasurer};
    use surface_app::{Application, Event, Runtime, View};

    /// A GPU that finishes frames only when the test says so.
    #[derive(Default)]
    struct Stand {
        pending: Vec<Box<dyn FnOnce() + Send>>,
        /// Frames that the GPU is done with, not yet polled.
        finished: usize,
    }
    impl Stand {
        fn finish(&mut self, frames: usize) {
            self.finished += frames;
        }
    }
    impl FrameGpu for Stand {
        fn poll(&mut self) {
            let ready = self.finished.min(self.pending.len());
            self.finished -= ready;
            for done in self.pending.drain(..ready) {
                done();
            }
        }
        fn on_work_done(&mut self, done: Box<dyn FnOnce() + Send>) {
            self.pending.push(done);
        }
    }

    fn gate() -> (FrameGate, Arc<AtomicUsize>) {
        let wakes = Arc::new(AtomicUsize::new(0));
        let count = wakes.clone();
        let gate = FrameGate::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
        });
        (gate, wakes)
    }

    fn draw(gate: &FrameGate, gpu: &mut Stand) -> bool {
        let admitted = gate.admit(gpu, false);
        if admitted {
            gate.submitted(gpu);
        }
        admitted
    }

    #[test]
    fn a_third_frame_is_skipped_while_two_are_in_flight() {
        let (gate, _) = gate();
        let mut gpu = Stand::default();
        assert!(draw(&gate, &mut gpu));
        assert!(draw(&gate, &mut gpu));
        assert!(!draw(&gate, &mut gpu));
        assert!(!draw(&gate, &mut gpu));
        assert_eq!(gpu.pending.len(), 2);
    }

    #[test]
    fn a_finished_frame_wakes_a_skipped_frame_once() {
        let (gate, wakes) = gate();
        let mut gpu = Stand::default();
        draw(&gate, &mut gpu);
        draw(&gate, &mut gpu);
        assert!(!draw(&gate, &mut gpu));
        assert!(gate.poll_skipped(&mut gpu).is_some());
        assert_eq!(wakes.load(Ordering::SeqCst), 0);
        gpu.finish(2);
        assert!(gate.poll_skipped(&mut gpu).is_none());
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        assert!(draw(&gate, &mut gpu));
    }

    #[test]
    fn frames_on_time_wake_nothing_and_let_the_loop_sleep() {
        let (gate, wakes) = gate();
        let mut gpu = Stand::default();
        for _ in 0..10 {
            assert!(draw(&gate, &mut gpu));
            assert!(gate.poll_skipped(&mut gpu).is_none());
            gpu.finish(1);
        }
        assert_eq!(wakes.load(Ordering::SeqCst), 0);
        assert!(gpu.pending.len() <= 1);
    }

    #[test]
    fn a_redraw_that_finds_the_frame_done_asks_for_no_second_one() {
        let (gate, wakes) = gate();
        let mut gpu = Stand::default();
        draw(&gate, &mut gpu);
        draw(&gate, &mut gpu);
        assert!(!draw(&gate, &mut gpu));
        gpu.finish(1);
        // The redraw of an input event comes before the timer.
        assert!(draw(&gate, &mut gpu));
        assert_eq!(wakes.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn configuring_the_surface_waits_for_an_idle_gpu() {
        let (gate, wakes) = gate();
        let mut gpu = Stand::default();
        draw(&gate, &mut gpu);
        assert!(!gate.admit(&mut gpu, true));
        gpu.finish(1);
        assert!(gate.poll_skipped(&mut gpu).is_none());
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        assert!(gate.admit(&mut gpu, true));
    }

    /// Each press adds the next letter.
    #[derive(Default)]
    struct Typed(String);
    impl Application for Typed {
        type Message = ();
        fn update(&mut self, (): ()) {
            self.0.push(char::from(b'a' + self.0.len() as u8));
        }
        fn view(&self) -> View<()> {
            let button = View::new(Node::new(Role::Button, "next").id("next")).on_press(());
            View::new(Node::new(Role::Window, "test")).children([button])
        }
    }
    struct Text;
    impl TextMeasurer for Text {
        fn measure(&mut self, text: &str, _: f32, _: Option<f32>) -> (f32, f32) {
            (text.len() as f32, 16.)
        }
    }

    /// The order of the native redraw: layout, then the gate, then the GPU.
    fn redraw(
        runtime: &mut Runtime<Typed>,
        gate: &FrameGate,
        gpu: &mut Stand,
        presented: &mut Vec<String>,
    ) {
        runtime.render_extended(200., 100., &mut Text).unwrap();
        if draw(gate, gpu) {
            presented.push(runtime.app().0.clone());
        }
    }

    #[test]
    fn keys_are_handled_in_order_while_frames_are_skipped_and_the_newest_state_is_drawn_once() {
        let (gate, wakes) = gate();
        let mut gpu = Stand::default();
        let mut runtime = Runtime::new(Typed::default()).unwrap();
        let mut presented = Vec::new();
        redraw(&mut runtime, &gate, &mut gpu, &mut presented);
        for event in [
            Event::FocusNext { reverse: false },
            Event::Activate,
            Event::Activate,
            Event::Activate,
        ] {
            runtime.dispatch(event).unwrap();
            redraw(&mut runtime, &gate, &mut gpu, &mut presented);
        }
        assert_eq!(runtime.app().0, "abc");
        assert_eq!(presented, ["", ""]);
        gpu.finish(2);
        assert!(gate.poll_skipped(&mut gpu).is_none());
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        redraw(&mut runtime, &gate, &mut gpu, &mut presented);
        assert_eq!(presented, ["", "", "abc"]);
        assert!(gate.poll_skipped(&mut gpu).is_none());
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
    }
}
