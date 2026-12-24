//! Frames in flight. The window thread skips a frame instead of waiting for a
//! late GPU (issue 585). See "When the GPU is late" in
//! `docs/architecture.md`.
use crate::late_frames::{system_clock, Clock, Stopwatch};
use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

/// What the gate needs from the GPU. Neither call may wait for it.
pub(crate) trait FrameGpu {
    /// Run the callbacks of finished work.
    fn poll(&mut self);
    /// Call `done` once, when the work submitted so far is done.
    fn on_work_done(&mut self, done: Box<dyn FnOnce() + Send>);
}

/// How many frames may be in flight. A surface keeps 3 drawables at most: one
/// on screen and 2 in flight. With 1, the CPU and GPU could not overlap.
const LIMIT: u8 = 2;
/// How long the loop sleeps before it polls again for a skipped frame.
const POLL: Duration = Duration::from_millis(4);

#[derive(Default)]
struct State {
    in_flight: u8,
    skipped: bool,
    /// How long frames were held.
    held: Stopwatch,
}

pub(crate) struct FrameGate {
    state: Arc<Mutex<State>>,
    wake: Arc<dyn Fn() + Send + Sync>,
    clock: Clock,
}

/// The state stays correct when a callback panicked.
fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

impl FrameGate {
    /// `wake` asks for a redraw. It runs when a frame finishes after one was
    /// skipped.
    pub(crate) fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self::with_clock(wake, system_clock())
    }

    pub(crate) fn with_clock(wake: impl Fn() + Send + Sync + 'static, clock: Clock) -> Self {
        Self {
            state: Arc::default(),
            wake: Arc::new(wake),
            clock,
        }
    }

    /// How long frames were held until `now`, since the start. It ends when a
    /// poll finds a frame done.
    pub(crate) fn held(&self, now: Instant) -> Duration {
        lock(&self.state).held.total(now)
    }

    /// True when a frame may be drawn now. `configure` says that the surface
    /// must be configured first, which needs an idle GPU.
    pub(crate) fn admit(&self, gpu: &mut impl FrameGpu, configure: bool) -> bool {
        // This call is the redraw that a finished frame would ask for.
        lock(&self.state).skipped = false;
        // The callbacks lock the state, so it is not held here.
        gpu.poll();
        let mut state = lock(&self.state);
        let limit = if configure { 1 } else { LIMIT };
        state.skipped = state.in_flight >= limit;
        // A frame that is not held reads no clock.
        if state.skipped && !state.held.runs() {
            state.held.start((self.clock)());
        } else if !state.skipped && state.held.runs() {
            state.held.stop((self.clock)());
        }
        !state.skipped
    }

    /// Count the frame that was just submitted.
    pub(crate) fn submitted(&self, gpu: &mut impl FrameGpu) {
        lock(&self.state).in_flight += 1;
        let state = self.state.clone();
        let wake = self.wake.clone();
        let clock = self.clock.clone();
        gpu.on_work_done(Box::new(move || {
            let skipped = {
                let mut state = lock(&state);
                state.in_flight = state.in_flight.saturating_sub(1);
                if state.skipped {
                    state.held.stop(clock());
                }
                std::mem::take(&mut state.skipped)
            };
            if skipped {
                wake();
            }
        }));
    }

    /// While a frame is skipped, run finished callbacks and return how long
    /// the event loop may sleep before the next look.
    pub(crate) fn poll_skipped(&self, gpu: &mut impl FrameGpu) -> Option<Duration> {
        if !lock(&self.state).skipped {
            return None;
        }
        gpu.poll();
        lock(&self.state).skipped.then_some(POLL)
    }
}

#[cfg(test)]
mod tests {
    use super::{FrameGate, FrameGpu};
    use std::{
        sync::{
            atomic::{AtomicUsize, Ordering},
            Arc, Mutex,
        },
        time::{Duration, Instant},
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

    /// The time of a held frame ends when the GPU is seen to be done, and not
    /// at the next redraw.
    #[test]
    fn a_frame_is_held_until_a_look_finds_an_earlier_one_done() {
        let ms = Duration::from_millis;
        for configure in [false, true] {
            // The look of the event loop, or the redraw itself.
            for by_poll in [true, false] {
                let time = Arc::new(Mutex::new(Instant::now()));
                let clock = time.clone();
                let now = || *time.lock().unwrap();
                let go = |time_ms| *time.lock().unwrap() += ms(time_ms);
                let gate = FrameGate::with_clock(|| {}, Arc::new(move || *clock.lock().unwrap()));
                let mut gpu = Stand::default();
                // One frame in flight is enough to hold a configure.
                for _ in 0..if configure { 1 } else { 2 } {
                    assert!(draw(&gate, &mut gpu));
                }
                go(50);
                assert_eq!(gate.held(now()), Duration::ZERO);
                assert!(!gate.admit(&mut gpu, configure));
                go(70);
                assert!(!gate.admit(&mut gpu, configure));
                assert_eq!(gate.held(now()), ms(70));
                gpu.finish(1);
                if by_poll {
                    assert!(gate.poll_skipped(&mut gpu).is_none());
                } else {
                    assert!(gate.admit(&mut gpu, configure));
                }
                go(500);
                assert_eq!(gate.held(now()), ms(70), "{configure} {by_poll}");
                assert!(gate.admit(&mut gpu, configure));
                assert_eq!(gate.held(now()), ms(70));
            }
        }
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

    /// The stand-in assumes that `poll` runs the callback of finished work.
    /// This checks it on a real adapter, with the renderer of the host.
    #[test]
    #[ignore = "requires a native GPU; run explicitly, never skip a missing adapter"]
    fn gpu_offscreen_polling_finishes_a_skipped_frame() {
        pollster::block_on(async {
            let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
            let adapter = surface_wgpu::Renderer::request(&instance, None)
                .await
                .expect("native GPU adapter is required");
            let mut renderer =
                surface_wgpu::Renderer::new(&adapter, wgpu::TextureFormat::Rgba8Unorm)
                    .await
                    .unwrap();
            let (gate, wakes) = gate();
            for _ in 0..2 {
                assert!(gate.admit(&mut renderer, false));
                renderer.queue.submit([]);
                gate.submitted(&mut renderer);
            }
            // The first poll may already see both frames done.
            if gate.admit(&mut renderer, true) {
                return;
            }
            let start = std::time::Instant::now();
            while let Some(sleep) = gate.poll_skipped(&mut renderer) {
                assert!(start.elapsed().as_secs() < 10, "no frame finished");
                std::thread::sleep(sleep);
            }
            assert_eq!(wakes.load(Ordering::SeqCst), 1);
        });
    }
}
