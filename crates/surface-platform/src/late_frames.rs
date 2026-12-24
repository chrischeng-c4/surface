//! Tells the application when a frame was shown late, or is still not shown
//! (issue 614). See "When a frame is late" in `docs/architecture.md`.
use std::{
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

/// A frame that is still not shown after this time is reported.
const STILL: Duration = Duration::from_secs(1);

/// A frame that was shown late, or is still not shown, and what it waited for.
/// See [`HostConfig::with_late_frames`](crate::HostConfig::with_late_frames).
///
/// The times count from `wanted` on. A thread that does not get the CPU makes
/// each of them longer, so a long time alone does not prove what was late. A
/// time that belongs to no field is not known here, for example because the
/// window's thread was busy.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct LateFrame {
    /// The start of the first redraw that the picture on screen does not have
    /// yet. When a Mac slept since then: the first look after the sleep.
    pub wanted: Instant,
    /// After `present()` returned. The display shows the frame later. `None`:
    /// the frame is still not shown.
    pub presented: Option<Instant>,
    /// How long the frame was held because earlier frames were not done: 2 of
    /// them, or 1 before the surface is configured. It ends when the host sees
    /// that one is done. The host looks every 4 ms, but not while the window's
    /// thread is busy or without the CPU, so that time can be in here too.
    pub gpu: Duration,
    /// How long a request for a drawable had no answer. The reason is not
    /// known: the display, the GPU or the system can hold the drawables, or the
    /// thread that asks did not get the CPU.
    pub drawable: Duration,
    /// The part of `drawable` inside `get_current_texture` itself. The rest is
    /// the time until the call started (macOS), and is not the display.
    pub drawable_call: Duration,
    /// Redraws that ran without the GPU work, also after an error of the
    /// surface. A redraw that was put off did not run.
    pub skipped: u32,
    /// How often the surface was configured.
    pub configured: u32,
    /// How long that took on the window's thread. On Windows a late GPU can be
    /// in it. On other systems no frame is in flight then.
    pub configure: Duration,
    /// Render, submit and present on the window's thread. Zero while the frame
    /// is not shown. The GPU draws later.
    pub draw: Duration,
}

/// Reads the time. A test moves its own.
pub(crate) type Clock = Arc<dyn Fn() -> Instant + Send + Sync>;

pub(crate) fn system_clock() -> Clock {
    Arc::new(Instant::now)
}

/// Adds up the time of something that starts and ends again and again.
#[derive(Default)]
pub(crate) struct Stopwatch {
    total: Duration,
    since: Option<Instant>,
}

impl Stopwatch {
    /// Goes on when it already runs.
    pub(crate) fn start(&mut self, now: Instant) {
        self.since.get_or_insert(now);
    }

    pub(crate) fn stop(&mut self, now: Instant) {
        self.total = self.total(now);
        self.since = None;
    }

    pub(crate) fn runs(&self) -> bool {
        self.since.is_some()
    }

    /// The time so far, with the part that still runs.
    pub(crate) fn total(&self, now: Instant) -> Duration {
        let open = self.since.map(|at| now.saturating_duration_since(at));
        self.total + open.unwrap_or_default()
    }
}

/// How long the frames of a window have waited since its start.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Waits {
    pub(crate) gpu: Duration,
    pub(crate) drawable: Duration,
    pub(crate) drawable_call: Duration,
    pub(crate) work: WorkDone,
}

/// The part of `Waits` that the window's thread did itself.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct WorkDone {
    skipped: u32,
    configured: u32,
    configure: Duration,
    draw: Duration,
}

/// Counts what the window's thread does for its frames.
#[derive(Default)]
pub(crate) struct Work {
    skipped: u32,
    configured: u32,
    configure: Stopwatch,
    draw: Stopwatch,
}

impl Work {
    /// A redraw ran without the GPU work.
    pub(crate) fn skipped(&mut self) {
        self.skipped = self.skipped.wrapping_add(1);
    }

    pub(crate) fn configure(&mut self, clock: impl Fn() -> Instant, configure: impl FnOnce()) {
        self.configured = self.configured.wrapping_add(1);
        self.configure.start(clock());
        configure();
        self.configure.stop(clock());
    }

    pub(crate) fn draw_starts(&mut self, now: Instant) {
        self.draw.start(now);
    }

    pub(crate) fn draw_ends(&mut self, now: Instant) {
        self.draw.stop(now);
    }

    pub(crate) fn done(&self, now: Instant) -> WorkDone {
        WorkDone {
            skipped: self.skipped,
            configured: self.configured,
            configure: self.configure.total(now),
            draw: self.draw.total(now),
        }
    }
}

/// A time, and how long the computer had slept by then.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Moment {
    pub(crate) at: Instant,
    /// The least and the most that it can be, in nanoseconds from any start.
    /// The clocks are read one after the other, so it is not known exactly.
    slept: (i64, i64),
}

impl Moment {
    pub(crate) fn now() -> Self {
        Self {
            at: Instant::now(),
            slept: slept(),
        }
    }

    /// `Instant` stands still while a Mac sleeps, so it does not show this.
    fn slept_since(&self, earlier: &Self) -> bool {
        // The clocks round in their own way. No sleep is this short.
        const ROUNDING: i64 = 1_000_000;
        self.slept.0 > earlier.slept.1 + ROUNDING
    }
}

#[cfg(target_os = "macos")]
fn slept() -> (i64, i64) {
    const CLOCK_MONOTONIC_RAW: u32 = 4;
    const CLOCK_UPTIME_RAW: u32 = 8;
    extern "C" {
        fn clock_gettime_nsec_np(clock: u32) -> u64;
    }
    // SAFETY: the function takes a number and reads a clock (macOS 10.12).
    let read = |clock| unsafe { clock_gettime_nsec_np(clock) } as i64;
    let before = read(CLOCK_UPTIME_RAW);
    let with_sleep = read(CLOCK_MONOTONIC_RAW);
    let after = read(CLOCK_UPTIME_RAW);
    (with_sleep - after, with_sleep - before)
}

/// Not known on other systems.
#[cfg(not(target_os = "macos"))]
fn slept() -> (i64, i64) {
    (0, 0)
}

/// The frame that the picture on screen does not have yet.
struct Wanted {
    since: Moment,
    before: Waits,
    /// The report after `STILL` was made.
    told: bool,
}

impl Wanted {
    fn report(&self, presented: Option<Instant>, now: Waits) -> LateFrame {
        LateFrame {
            wanted: self.since.at,
            presented,
            gpu: now.gpu.saturating_sub(self.before.gpu),
            drawable: now.drawable.saturating_sub(self.before.drawable),
            drawable_call: now.drawable_call.saturating_sub(self.before.drawable_call),
            skipped: now.work.skipped.wrapping_sub(self.before.work.skipped),
            configured: now
                .work
                .configured
                .wrapping_sub(self.before.work.configured),
            configure: now
                .work
                .configure
                .saturating_sub(self.before.work.configure),
            draw: now.work.draw.saturating_sub(self.before.work.draw),
        }
    }
}

/// Follows the frame that is wanted and reports it when it is late. The host
/// holds no lock and borrows no runtime when it calls this.
pub(crate) struct LateFrames {
    limit: Duration,
    /// The mutex is never locked: `get_mut` needs no lock. It only keeps this,
    /// and `HostConfig` on Linux and Windows, `Sync`.
    report: Mutex<Box<dyn Fn(LateFrame) + Send>>,
    frame: Option<Wanted>,
}

impl LateFrames {
    pub(crate) fn new(limit: Duration, report: impl Fn(LateFrame) + Send + 'static) -> Self {
        Self {
            limit,
            report: Mutex::new(Box::new(report)),
            frame: None,
        }
    }

    /// A redraw starts. `visible`: the window can show a frame.
    pub(crate) fn wanted(&mut self, now: Moment, visible: bool, waits: Waits) {
        if !visible {
            self.frame = None;
            return;
        }
        if self
            .frame
            .as_ref()
            .is_some_and(|frame| !now.slept_since(&frame.since))
        {
            return;
        }
        self.frame = Some(Wanted {
            since: now,
            before: waits,
            told: false,
        });
    }

    fn tell(&mut self, late: LateFrame) {
        let report = self.report.get_mut();
        report.unwrap_or_else(PoisonError::into_inner)(late);
    }

    /// The window was hidden or covered. The next redraw starts a new frame.
    pub(crate) fn forget(&mut self) {
        self.frame = None;
    }

    /// `present()` returned at `now`.
    pub(crate) fn presented(
        &mut self,
        now: Moment,
        visible: impl FnOnce() -> bool,
        waits: impl FnOnce() -> Waits,
    ) {
        let Some(frame) = self.frame.take() else {
            return;
        };
        let took = now.at.saturating_duration_since(frame.since.at);
        // The loop has no turn at `STILL` while this thread is blocked.
        let late = took >= STILL || took > self.limit;
        if late && !now.slept_since(&frame.since) && visible() {
            self.tell(frame.report(Some(now.at), waits()));
        }
    }

    /// The event loop is about to sleep. Returns how long it may sleep until
    /// the report for a frame that is still not shown.
    pub(crate) fn poll(
        &mut self,
        now: Moment,
        visible: impl FnOnce() -> bool,
        waits: impl FnOnce() -> Waits,
    ) -> Option<Duration> {
        let frame = self.frame.as_mut()?;
        if !visible() {
            self.frame = None;
            return None;
        }
        if now.slept_since(&frame.since) {
            // Nobody may ask for a redraw, and the picture may still not move.
            *frame = Wanted {
                since: now,
                before: waits(),
                told: false,
            };
            return Some(STILL);
        }
        if frame.told {
            return None;
        }
        let left = STILL.saturating_sub(now.at.saturating_duration_since(frame.since.at));
        if !left.is_zero() {
            return Some(left);
        }
        frame.told = true;
        let report = frame.report(None, waits());
        self.tell(report);
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{Clock, LateFrame, LateFrames, Moment, Waits, Work};
    use crate::{
        acquire::Acquirer,
        frame_gate::{FrameGate, FrameGpu},
        pacing::{next_frame, next_wait, PutOff, Screen, Wait},
    };
    use std::{
        panic::{catch_unwind, AssertUnwindSafe},
        sync::{
            atomic::{AtomicU32, Ordering::SeqCst},
            mpsc::{channel, Receiver, Sender},
            Arc, Mutex,
        },
        time::{Duration, Instant},
    };

    const fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }
    const LIMIT: Duration = ms(100);
    const SIZE: (u32, u32) = (64, 64);
    /// For the answer of a thread. It is not a time that a test measures.
    const LONG: Duration = Duration::from_secs(20);

    /// A clock that only the test moves.
    #[derive(Clone)]
    struct Hands(Arc<Mutex<Instant>>);
    impl Hands {
        fn now(&self) -> Instant {
            *self.0.lock().unwrap()
        }
        fn go(&self, time: Duration) {
            *self.0.lock().unwrap() += time;
        }
        fn clock(&self) -> Clock {
            let hands = self.clone();
            Arc::new(move || hands.now())
        }
    }

    /// A GPU that finishes frames only when the test says so.
    #[derive(Default)]
    struct Gpu {
        pending: Vec<Box<dyn FnOnce() + Send>>,
        finished: usize,
    }
    impl FrameGpu for Gpu {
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

    /// The parts of the host that wait, as `Gpu` in `lib.rs` puts them together.
    struct Parts {
        gate: Arc<FrameGate>,
        gpu: Gpu,
        drawables: Arc<Acquirer<()>>,
        size: (u32, u32),
        work: Work,
        hands: Hands,
        /// How long a configure takes.
        configure: Duration,
        /// How many drawables come with the answer "configure again".
        outdated: u32,
        broken: bool,
    }
    impl Parts {
        fn waits(&self, now: Instant) -> Waits {
            Waits {
                gpu: self.gate.held(now),
                drawable: self.drawables.waited(now),
                drawable_call: self.drawables.called(now),
                work: self.work.done(now),
            }
        }
    }
    impl Screen for Parts {
        /// False: the surface must be configured again.
        type Frame = bool;
        fn size(&self) -> Option<(u32, u32)> {
            (!self.broken).then_some(self.size)
        }
        fn admit(&mut self, configure: bool) -> bool {
            self.gate.admit(&mut self.gpu, configure)
        }
        fn release(&mut self) -> bool {
            self.drawables.release()
        }
        fn configure(&mut self, size: (u32, u32)) {
            let hands = self.hands.clone();
            self.work
                .configure(|| hands.now(), || hands.go(self.configure));
            self.size = size;
            self.broken = false;
        }
        fn display(&mut self) -> Wait {
            self.drawables.expect()
        }
        fn frame(&mut self) -> Option<bool> {
            self.drawables.take()?;
            self.broken = self.outdated > 0;
            self.outdated = self.outdated.saturating_sub(1);
            Some(!self.broken)
        }
    }

    /// An event loop without a window. Its steps are those of the host.
    struct Window {
        hands: Hands,
        slept: Duration,
        parts: Parts,
        /// Gives one drawable.
        display: Sender<()>,
        /// A redraw that a drawable or a finished frame asked for.
        redraws: Receiver<()>,
        put_off: PutOff,
        late: Option<LateFrames>,
        reports: Arc<Mutex<Vec<LateFrame>>>,
        visible: bool,
        size: (u32, u32),
        shown: u32,
        /// How long render, submit and present take.
        draw: Duration,
        /// How often a timer woke the loop.
        timers: u32,
    }

    fn window() -> Window {
        let hands = Hands(Arc::new(Mutex::new(Instant::now())));
        let (display, next) = channel();
        let next = Mutex::new(next);
        let (redraw, redraws) = channel();
        let ask = move || {
            let _ = redraw.send(());
        };
        let drawables = Acquirer::with_clock(
            // It ends with the window, which drops the display.
            move || next.lock().unwrap().recv().unwrap_or(()),
            ask.clone(),
            hands.clock(),
        )
        .unwrap();
        let reports = Arc::new(Mutex::new(Vec::new()));
        let seen = reports.clone();
        Window {
            parts: Parts {
                gate: Arc::new(FrameGate::with_clock(ask, hands.clock())),
                gpu: Gpu::default(),
                drawables: Arc::new(drawables),
                size: SIZE,
                work: Work::default(),
                hands: hands.clone(),
                configure: Duration::ZERO,
                outdated: 0,
                broken: false,
            },
            hands,
            slept: Duration::ZERO,
            display,
            redraws,
            put_off: PutOff::default(),
            late: Some(LateFrames::new(LIMIT, move |late| {
                seen.lock().unwrap().push(late);
            })),
            reports,
            visible: true,
            size: SIZE,
            shown: 0,
            draw: Duration::ZERO,
            timers: 0,
        }
    }

    impl Window {
        fn moment(&self) -> Moment {
            let slept = self.slept.as_nanos() as i64;
            Moment {
                at: self.hands.now(),
                slept: (slept, slept),
            }
        }

        /// `Host::redraw_requested` and `Host::draw_frame`.
        fn redraw(&mut self) {
            let now = self.moment();
            if let Some(late) = &mut self.late {
                late.wanted(now, self.visible, self.parts.waits(now.at));
            }
            let wait = next_wait(&mut self.parts, self.size);
            if self.put_off.begin(wait, now.at) {
                return;
            }
            match next_frame(&mut self.parts, self.size) {
                None => {
                    self.put_off.skipped(now.at);
                    self.parts.work.skipped();
                    return;
                }
                Some(false) => panic!("no test needs a second configure"),
                Some(true) => {}
            }
            self.parts.work.draw_starts(self.hands.now());
            self.hands.go(self.draw);
            self.parts.work.draw_ends(self.hands.now());
            self.shown += 1;
            self.parts.gate.submitted(&mut self.parts.gpu);
            let now = self.moment();
            if let Some(late) = &mut self.late {
                late.presented(now, || self.visible, || self.parts.waits(now.at));
            }
        }

        /// `Host::about_to_wait`. True when a redraw is asked for.
        fn about_to_wait(&mut self) -> (bool, Option<Duration>) {
            let mut asked = false;
            let skipped = self.parts.gate.poll_skipped(&mut self.parts.gpu);
            let now = self.moment();
            let put_off = self.put_off.poll(now.at, || asked = true);
            let late = self
                .late
                .as_mut()
                .and_then(|late| late.poll(now, || self.visible, || self.parts.waits(now.at)));
            let sleep = [skipped, put_off, late].into_iter().flatten().min();
            (asked, sleep)
        }

        /// Run the loop for this time without an event from outside.
        fn run(&mut self, time: Duration) {
            let end = self.hands.now() + time;
            loop {
                while self.redraws.try_recv().is_ok() {
                    self.redraw();
                }
                let (asked, sleep) = self.about_to_wait();
                if asked {
                    self.redraw();
                    continue;
                }
                if self.redraws.try_recv().is_ok() {
                    self.redraw();
                    continue;
                }
                let left = end - self.hands.now();
                match sleep {
                    Some(sleep) if sleep <= left => {
                        self.hands.go(sleep);
                        self.timers += 1;
                    }
                    _ => {
                        self.hands.go(left);
                        return;
                    }
                }
            }
        }

        /// The display gives the drawable that a redraw waits for, and the loop
        /// does what it was asked to do. No time passes.
        fn drawable_comes(&mut self) {
            self.display.send(()).unwrap();
            self.redraws.recv_timeout(LONG).expect("a wake");
            self.redraw();
        }

        /// A frame on time: its drawable is there.
        fn frame(&mut self) {
            let shown = self.shown;
            self.display.send(()).unwrap();
            self.redraw();
            if self.shown == shown {
                // The thread needed more than 2 ms on a busy machine.
                self.redraws.recv_timeout(LONG).expect("a wake");
                self.redraw();
            }
            assert_eq!(self.shown, shown + 1);
        }

        fn reports(&self) -> Vec<LateFrame> {
            self.reports.lock().unwrap().clone()
        }
    }

    #[test]
    fn a_late_display_is_reported_once_as_the_wait_for_a_drawable() {
        let mut window = window();
        let start = window.hands.now();
        window.redraw();
        window.run(ms(300));
        assert!(window.reports().is_empty());
        window.drawable_comes();
        window.run(ms(5000));
        let [late] = window.reports()[..] else {
            panic!("{:?}", window.reports());
        };
        assert_eq!(late.wanted, start);
        assert_eq!(late.presented, Some(start + ms(300)));
        assert_eq!(late.drawable, ms(300));
        assert_eq!(late.gpu, Duration::ZERO);
    }

    #[test]
    fn a_late_gpu_is_reported_as_the_wait_for_the_gpu() {
        let mut window = window();
        window.frame();
        window.frame();
        window.hands.go(ms(50));
        let start = window.hands.now();
        window.redraw();
        window.run(ms(300));
        assert_eq!(window.shown, 2, "2 frames are in flight");
        window.parts.gpu.finished = 2;
        window.display.send(()).unwrap();
        // The poll finds the frames done, and the drawable may need a wake.
        window.run(Duration::ZERO);
        if window.shown == 2 {
            window.redraws.recv_timeout(LONG).expect("a wake");
            window.redraw();
        }
        let [late] = window.reports()[..] else {
            panic!("{:?}", window.reports());
        };
        assert_eq!(late.wanted, start);
        assert!(late.presented.is_some());
        assert!(late.gpu >= ms(296) && late.gpu <= ms(304), "{late:?}");
        assert_eq!(late.drawable, Duration::ZERO);
    }

    #[test]
    fn a_frame_that_never_comes_is_reported_after_a_second_without_an_event() {
        let mut window = window();
        let start = window.hands.now();
        window.redraw();
        window.run(ms(999));
        assert!(window.reports().is_empty());
        let timers = window.timers;
        window.run(ms(60_000));
        assert_eq!(window.timers, timers + 1, "the loop is woken once");
        assert_eq!(window.about_to_wait(), (false, None), "no timer is left");
        let [still] = window.reports()[..] else {
            panic!("{:?}", window.reports());
        };
        assert_eq!((still.wanted, still.presented), (start, None));
        assert_eq!((still.drawable, still.gpu), (ms(1000), Duration::ZERO));
        window.drawable_comes();
        window.run(ms(5000));
        let [_, shown] = window.reports()[..] else {
            panic!("{:?}", window.reports());
        };
        let end = start + ms(60_999);
        assert_eq!((shown.wanted, shown.presented), (start, Some(end)));
        assert_eq!(shown.drawable, ms(60_999));
    }

    #[test]
    fn a_gpu_that_never_finishes_is_reported_once_after_a_second() {
        let mut window = window();
        window.frame();
        window.frame();
        window.redraw();
        window.run(ms(3000));
        let [still] = window.reports()[..] else {
            panic!("{:?}", window.reports());
        };
        assert_eq!(still.presented, None);
        assert_eq!((still.gpu, still.drawable), (ms(1000), Duration::ZERO));
    }

    #[test]
    fn a_frame_that_was_told_is_reported_again_also_below_the_limit() {
        let mut window = window();
        let reports = window.reports.clone();
        window.late = Some(LateFrames::new(ms(5000), move |late| {
            reports.lock().unwrap().push(late);
        }));
        window.redraw();
        window.run(ms(1500));
        window.drawable_comes();
        let shown: Vec<_> = window.reports().iter().map(|l| l.presented).collect();
        assert!(matches!(shown[..], [None, Some(_)]), "{shown:?}");
        // Without the first report, the limit alone decides.
        window.redraw();
        window.run(ms(900));
        window.drawable_comes();
        assert_eq!(window.reports().len(), 2);
    }

    /// The window's thread was blocked, so the loop had no turn at 1 s.
    #[test]
    fn a_frame_that_needed_a_second_is_reported_also_below_the_limit() {
        for (needed, told) in [(999, 0), (1000, 1), (3000, 1)] {
            let mut window = window();
            let reports = window.reports.clone();
            window.late = Some(LateFrames::new(ms(5000), move |late| {
                reports.lock().unwrap().push(late);
            }));
            window.draw = ms(needed);
            window.frame();
            assert_eq!(window.reports().len(), told, "{needed} ms");
        }
    }

    /// A frame that the test drives by itself, without a window.
    fn alone() -> (LateFrames, Arc<Mutex<Vec<LateFrame>>>, Moment) {
        let reports = Arc::new(Mutex::new(Vec::new()));
        let seen = reports.clone();
        let late = LateFrames::new(LIMIT, move |late| seen.lock().unwrap().push(late));
        let start = Moment {
            at: Instant::now(),
            slept: (0, 0),
        };
        (late, reports, start)
    }
    fn later(start: Moment, time: Duration, slept: Duration) -> Moment {
        let slept = slept.as_nanos() as i64;
        Moment {
            at: start.at + time,
            slept: (slept, slept),
        }
    }

    /// Each step looks for itself, also when the loop had no turn between them.
    #[test]
    fn each_step_sees_a_hidden_window_and_a_sleep_by_itself() {
        let hour = Duration::from_secs(3600);
        let none = Duration::ZERO;
        // Covered while it was drawn.
        let (mut late, reports, start) = alone();
        late.wanted(start, true, Waits::default());
        late.presented(later(start, ms(300), none), || false, Waits::default);
        // Covered when it was wanted.
        late.wanted(start, false, Waits::default());
        late.presented(later(start, ms(300), none), || true, Waits::default);
        // Covered at a later redraw.
        late.wanted(start, true, Waits::default());
        late.wanted(later(start, ms(50), none), false, Waits::default());
        late.presented(later(start, ms(300), none), || true, Waits::default);
        // Slept while it was drawn.
        late.wanted(start, true, Waits::default());
        late.presented(later(start, ms(300), hour), || true, Waits::default);
        assert!(reports.lock().unwrap().is_empty(), "{reports:?}");
        // Slept before a later redraw, which starts again.
        late.wanted(start, true, Waits::default());
        let again = later(start, ms(50), hour);
        late.wanted(again, true, Waits::default());
        late.presented(later(start, ms(350), hour), || true, Waits::default);
        let reports = reports.lock().unwrap().clone();
        let wanted: Vec<_> = reports.iter().map(|late| late.wanted).collect();
        assert_eq!(wanted, [again.at]);
    }

    #[test]
    fn frames_on_time_give_no_report_and_leave_no_timer() {
        let mut window = window();
        for _ in 0..200 {
            window.frame();
            window.parts.gpu.finished = 1;
            assert_eq!(window.about_to_wait(), (false, None));
            window.hands.go(ms(16));
        }
        // Exactly at the limit is not late.
        window.redraw();
        window.run(LIMIT);
        window.drawable_comes();
        // A quiet window waits for nothing.
        window.run(ms(60_000));
        assert!(window.reports().is_empty(), "{:?}", window.reports());
    }

    #[test]
    fn a_hidden_window_gives_no_report_and_has_no_timer() {
        // Hidden from the start: the display gives it no drawable.
        let mut window = window();
        window.visible = false;
        window.redraw();
        window.run(ms(200));
        assert_eq!(window.about_to_wait(), (false, None));
        window.run(ms(5000));
        window.drawable_comes();
        assert!(window.reports().is_empty(), "{:?}", window.reports());
    }

    #[test]
    fn a_window_that_was_covered_for_a_moment_gives_no_report() {
        // Seen by an event or by a look of the loop.
        for (event, second) in [(true, false), (true, true), (false, false), (false, true)] {
            let mut window = window();
            window.redraw();
            window.run(if second { ms(1200) } else { ms(300) });
            window.reports.lock().unwrap().clear();
            if event {
                window.late.as_mut().unwrap().forget();
            } else {
                window.visible = false;
                window.about_to_wait();
                window.visible = true;
            }
            window.run(ms(5000));
            window.drawable_comes();
            let reports = window.reports();
            assert!(reports.is_empty(), "{event} {second}: {reports:?}");
        }
        let mut window = window();
        window.redraw();
        window.run(ms(300));
        window.visible = false;
        window.drawable_comes();
        assert!(window.reports().is_empty(), "{:?}", window.reports());
    }

    #[test]
    fn a_window_that_is_shown_again_starts_a_new_frame() {
        let mut window = window();
        window.redraw();
        window.run(ms(700));
        window.late.as_mut().unwrap().forget();
        window.run(ms(700));
        // `Occluded(false)` asks for a redraw. The old request is still open.
        let again = window.hands.now();
        window.redraw();
        window.run(ms(300));
        window.drawable_comes();
        let [late] = window.reports()[..] else {
            panic!("{:?}", window.reports());
        };
        assert_eq!(late.wanted, again);
        assert_eq!(late.drawable, ms(300), "only the part since `wanted`");
    }

    /// No report reaches back over a sleep. A picture that still stands still
    /// while the computer is awake is told, and nothing asks for a redraw here.
    #[test]
    fn after_a_sleep_the_measurement_starts_again() {
        for before in [ms(10), ms(300), ms(999), ms(1500)] {
            let mut window = window();
            window.redraw();
            window.run(before);
            window.reports.lock().unwrap().clear();
            // `Instant` stands still meanwhile.
            window.slept += Duration::from_secs(3600);
            let awake = window.hands.now();
            window.run(ms(5000));
            let timers = window.about_to_wait();
            assert_eq!(timers, (false, None), "no timer is left");
            window.drawable_comes();
            let [still, shown] = window.reports()[..] else {
                panic!("{before:?}: {:?}", window.reports());
            };
            assert_eq!((still.wanted, still.presented), (awake, None));
            assert_eq!(still.drawable, ms(1000));
            assert_eq!(shown.wanted, awake);
            assert_eq!(shown.presented, Some(awake + ms(5000)));
            assert_eq!(shown.drawable, ms(5000));
        }
        // Hidden after the sleep: nothing is measured.
        let mut window = window();
        window.redraw();
        window.run(ms(300));
        window.slept += Duration::from_secs(3600);
        window.visible = false;
        window.run(ms(5000));
        window.visible = true;
        window.run(ms(5000));
        assert!(window.reports().is_empty(), "{:?}", window.reports());
    }

    #[test]
    fn a_frame_right_after_a_sleep_gives_no_report() {
        // The loop did not turn between the sleep and the frame.
        let mut window = window();
        window.redraw();
        window.run(ms(300));
        window.slept += Duration::from_secs(5);
        window.display.send(()).unwrap();
        window.redraws.recv_timeout(LONG).expect("a wake");
        window.redraw();
        assert!(window.reports().is_empty(), "{:?}", window.reports());
        // The next frame is measured again.
        window.redraw();
        window.run(ms(300));
        window.drawable_comes();
        assert_eq!(window.reports().len(), 1);
    }

    #[test]
    fn a_busy_window_thread_does_not_make_the_wait_for_a_drawable_longer() {
        let mut window = window();
        window.redraw();
        window.hands.go(ms(10));
        window.display.send(()).unwrap();
        // The thread has answered. The window's thread is busy until 500 ms.
        window.redraws.recv_timeout(LONG).expect("a wake");
        window.hands.go(ms(490));
        window.redraw();
        let [late] = window.reports()[..] else {
            panic!("{:?}", window.reports());
        };
        assert_eq!(late.presented, Some(late.wanted + ms(500)));
        assert_eq!((late.drawable, late.gpu), (ms(10), Duration::ZERO));
    }

    #[test]
    fn each_frame_counts_only_its_own_waits() {
        let mut window = window();
        for wait in [200, 400, 300] {
            window.redraw();
            window.run(ms(wait));
            window.drawable_comes();
            window.parts.gpu.finished = 1;
            window.run(ms(50));
        }
        let waits: Vec<_> = window.reports().iter().map(|l| l.drawable).collect();
        assert_eq!(waits, [ms(200), ms(400), ms(300)]);
    }

    #[test]
    fn a_new_size_adds_the_waits_of_both_drawables() {
        let mut window = window();
        window.redraw();
        window.run(ms(50));
        window.size = (96, 64);
        window.redraw();
        window.run(ms(100));
        // The drawable of the old size is dropped, and a new one is asked for.
        window.drawable_comes();
        assert_eq!(window.shown, 0);
        window.run(ms(200));
        window.drawable_comes();
        assert_eq!((window.shown, window.parts.size), (1, (96, 64)));
        let [late] = window.reports()[..] else {
            panic!("{:?}", window.reports());
        };
        assert_eq!(late.drawable, ms(350));
    }

    #[test]
    fn a_new_size_and_an_outdated_surface_are_counted_as_configured() {
        let mut window = window();
        window.parts.configure = ms(30);
        // The first drawable is of the old size, the second one is outdated.
        window.redraw();
        window.size = (96, 64);
        window.run(ms(100));
        window.parts.outdated = 1;
        window.drawable_comes();
        window.run(ms(50));
        window.drawable_comes();
        window.run(ms(50));
        window.drawable_comes();
        assert_eq!(window.shown, 1);
        let [late] = window.reports()[..] else {
            panic!("{:?}", window.reports());
        };
        assert_eq!((late.configured, late.configure), (2, ms(60)));
        assert_eq!(late.drawable, ms(200), "{late:?}");
        // The next frame has none.
        window.redraw();
        window.run(ms(300));
        window.drawable_comes();
        let last = window.reports()[1];
        assert_eq!((last.configured, last.configure), (0, Duration::ZERO));
    }

    #[test]
    fn redraws_without_the_gpu_work_are_counted() {
        let mut window = window();
        window.redraw();
        // The redraw at 100 ms runs without a drawable. Five more follow, each
        // later than the pace of about 17 ms.
        window.run(ms(110));
        for _ in 0..5 {
            window.run(ms(20));
            window.redraw();
        }
        window.run(ms(2000));
        window.drawable_comes();
        let skipped: Vec<_> = window.reports().iter().map(|l| l.skipped).collect();
        assert_eq!(skipped, [6, 6]);
        window.redraw();
        window.run(ms(300));
        window.drawable_comes();
        assert_eq!(window.reports()[2].skipped, 1);
    }

    #[test]
    fn the_work_of_the_window_thread_is_told_when_the_frame_is_shown() {
        let mut window = window();
        window.draw = ms(130);
        // The display is on time, and the draw is not.
        window.frame();
        let [late] = window.reports()[..] else {
            panic!("{:?}", window.reports());
        };
        assert_eq!((late.draw, late.drawable), (ms(130), Duration::ZERO));
        assert_eq!(late.presented, Some(late.wanted + ms(130)));
        // Not shown: no draw, also not the one before.
        window.redraw();
        window.run(ms(1500));
        let still = window.reports()[1];
        assert_eq!((still.presented, still.draw), (None, Duration::ZERO));
        window.drawable_comes();
        assert_eq!(window.reports()[2].draw, ms(130));
    }

    #[test]
    fn the_call_for_a_drawable_is_told_while_it_has_no_answer() {
        let mut window = window();
        window.redraw();
        // The thread notes the start of its call before it waits.
        let drawables = window.parts.drawables.clone();
        let since = Instant::now();
        while !drawables.calls() {
            assert!(since.elapsed() < LONG, "the thread did not run");
            std::thread::yield_now();
        }
        window.run(ms(2000));
        window.drawable_comes();
        let calls: Vec<_> = window.reports().iter().map(|l| l.drawable_call).collect();
        assert_eq!(calls, [ms(1000), ms(2000)]);
    }

    #[test]
    fn without_the_callback_the_loop_wakes_as_before() {
        let mut quiet = window();
        quiet.late = None;
        quiet.redraw();
        quiet.run(ms(60_000));
        assert_eq!(quiet.about_to_wait(), (false, None));
        let mut told = window();
        told.redraw();
        told.run(ms(60_000));
        // The redraw after 100 ms is there in both.
        assert_eq!((quiet.timers, told.timers), (1, 2));
        assert_eq!(told.reports().len(), 1);
        quiet.drawable_comes();
        assert_eq!(quiet.shown, 1);
    }

    /// A lock that is held would block here for ever.
    #[test]
    fn the_callback_runs_without_a_lock() {
        let mut window = window();
        let (gate, drawables) = (window.parts.gate.clone(), window.parts.drawables.clone());
        let hands = window.hands.clone();
        let calls = Arc::new(AtomicU32::new(0));
        let count = calls.clone();
        window.late = Some(LateFrames::new(LIMIT, move |_| {
            gate.held(hands.now());
            drawables.waited(hands.now());
            drawables.release();
            count.fetch_add(1, SeqCst);
        }));
        window.redraw();
        window.run(ms(2000));
        window.drawable_comes();
        assert_eq!(calls.load(SeqCst), 2);
    }

    #[test]
    fn a_panic_in_the_callback_is_not_hidden() {
        let mut window = window();
        window.late = Some(LateFrames::new(LIMIT, |_| panic!("the app failed")));
        window.redraw();
        assert!(catch_unwind(AssertUnwindSafe(|| window.run(ms(2000)))).is_err());
        assert!(catch_unwind(AssertUnwindSafe(|| window.drawable_comes())).is_err());
    }

    #[test]
    fn the_clock_of_this_computer_sees_no_sleep_without_one() {
        let first = Moment::now();
        for _ in 0..1000 {
            let now = Moment::now();
            assert!(now.at >= first.at);
            assert!(now.slept.0 <= now.slept.1);
            // Not the other way round: that would be a sleep in this loop.
            assert!(!now.slept_since(&first), "{first:?} {now:?}");
        }
        let second = 1_000_000_000;
        let later = Moment {
            slept: (first.slept.0 + second, first.slept.1 + second),
            ..first
        };
        let late_read = Moment {
            slept: (first.slept.0 - second, first.slept.1),
            ..first
        };
        assert!(!late_read.slept_since(&first), "the thread lost the CPU");
        // The reading is as wide as the time between the two clocks.
        if first.slept.1 - first.slept.0 < second / 2 {
            assert!(later.slept_since(&first));
        }
    }

    /// `HostConfig` holds it, and is both on Linux and Windows.
    #[test]
    fn the_follower_can_go_to_another_thread() {
        fn check<T: Send + Sync>() {}
        check::<LateFrames>();
    }

    #[test]
    fn the_config_keeps_the_callback() {
        let config = crate::HostConfig::<()>::new(crate::Options::default());
        assert!(config.late_frames.is_none());
        let seen = Arc::new(Mutex::new(None));
        let set = seen.clone();
        let config = config.with_late_frames(LIMIT, move |late| {
            *set.lock().unwrap() = late.presented;
        });
        let mut late = config.late_frames.expect("the callback");
        let start = Moment::now();
        let end = Moment {
            at: start.at + ms(101),
            ..start
        };
        late.wanted(start, true, Waits::default());
        late.presented(end, || true, Waits::default);
        assert_eq!(*seen.lock().unwrap(), Some(end.at));
    }
}
