//! Gets the next drawable on a thread of its own, so the window thread can
//! handle input meanwhile (issue 585). See "Waiting for a drawable" in
//! `docs/architecture.md`.
use crate::{
    late_frames::{system_clock, Clock, Stopwatch},
    pacing::Wait,
};
use std::{
    panic::{catch_unwind, resume_unwind, AssertUnwindSafe},
    sync::{
        mpsc::{channel, Sender},
        Arc, Condvar, Mutex, MutexGuard,
    },
    thread,
    time::{Duration, Instant},
};

/// How long a redraw waits for its drawable. An idle window gets one sooner.
const WAIT: Duration = Duration::from_millis(2);

/// How long redraws are put off for one drawable.
const PATIENCE: Duration = Duration::from_millis(100);

enum Slot<F> {
    /// No request is open.
    Idle,
    /// The thread is getting a drawable. `missed`: a redraw went on without it.
    Asked {
        missed: bool,
        since: Instant,
    },
    Ready(thread::Result<F>),
    /// Nobody will take the answer.
    Closed,
}

struct Shared<F> {
    slot: Mutex<Slot<F>>,
    ready: Condvar,
    /// How long requests were open. It is locked for a moment only, also while
    /// `slot` is locked, and never the other way round.
    waited: Mutex<Waited>,
}

#[derive(Default)]
struct Waited {
    /// From a request to its answer.
    asked: Stopwatch,
    /// The part of it inside `get`.
    call: Stopwatch,
}

impl<F> Shared<F> {
    /// No code that can panic runs under the lock.
    fn lock(&self) -> MutexGuard<'_, Slot<F>> {
        self.slot.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn waited(&self) -> MutexGuard<'_, Waited> {
        self.waited.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub(crate) struct Acquirer<F> {
    shared: Arc<Shared<F>>,
    ask: Sender<()>,
    clock: Clock,
}

impl<F: Send + 'static> Acquirer<F> {
    /// `get` may block. `wake` asks for a redraw. It runs when an answer
    /// arrives after a redraw went on without it. The thread ends after its
    /// last request when this is dropped; nothing waits for it.
    pub(crate) fn new(
        get: impl Fn() -> F + Send + 'static,
        wake: impl Fn() + Send + 'static,
    ) -> std::io::Result<Self> {
        Self::with_clock(get, wake, system_clock())
    }

    pub(crate) fn with_clock(
        get: impl Fn() -> F + Send + 'static,
        wake: impl Fn() + Send + 'static,
        clock: Clock,
    ) -> std::io::Result<Self> {
        let shared = Arc::new(Shared {
            slot: Mutex::new(Slot::Idle),
            ready: Condvar::new(),
            waited: Mutex::default(),
        });
        let (ask, asked) = channel();
        let answer = shared.clone();
        let time = clock.clone();
        thread::Builder::new()
            .name("surface-acquire".into())
            .spawn(move || {
                while asked.recv().is_ok() {
                    answer.waited().call.start(time());
                    let frame = catch_unwind(AssertUnwindSafe(&get));
                    let answered = time();
                    let old = {
                        let mut slot = answer.lock();
                        if matches!(*slot, Slot::Closed) {
                            // `get` still holds the surface.
                            break;
                        }
                        {
                            let mut waited = answer.waited();
                            waited.asked.stop(answered);
                            waited.call.stop(answered);
                        }
                        std::mem::replace(&mut *slot, Slot::Ready(frame))
                    };
                    answer.ready.notify_one();
                    // Not under the lock: `wake` is code of the caller.
                    if matches!(old, Slot::Asked { missed: true, .. }) {
                        wake();
                    }
                }
            })?;
        Ok(Self { shared, ask, clock })
    }

    /// How long requests had no answer until `now`, since the start.
    pub(crate) fn waited(&self, now: Instant) -> Duration {
        self.shared.waited().asked.total(now)
    }

    /// The part of `waited` inside `get`. The rest is the time until the
    /// thread ran.
    pub(crate) fn called(&self, now: Instant) -> Duration {
        self.shared.waited().call.total(now)
    }

    #[cfg(test)]
    pub(crate) fn calls(&self) -> bool {
        self.shared.waited().call.runs()
    }

    /// How long the next redraw may be put off, or `None` when it must run
    /// now: a drawable is ready, or the display is late by more than
    /// `PATIENCE`.
    pub(crate) fn put_off(&self) -> Option<Duration> {
        match &*self.wait() {
            Slot::Asked { since, .. } => PATIENCE
                .checked_sub((self.clock)().saturating_duration_since(*since))
                .filter(|left| !left.is_zero()),
            _ => None,
        }
    }

    /// What the next redraw can expect.
    pub(crate) fn expect(&self) -> Wait {
        match self.put_off() {
            Some(left) => Wait::For(left),
            None if matches!(*self.shared.lock(), Slot::Asked { .. }) => Wait::Late,
            None => Wait::Ready,
        }
    }

    /// The next drawable, or `None` when it is not there in time.
    pub(crate) fn take(&self) -> Option<F> {
        let mut slot = self.wait();
        if matches!(*slot, Slot::Asked { .. }) {
            return None;
        }
        let answer = std::mem::replace(&mut *slot, Slot::Idle);
        drop(slot);
        match answer {
            Slot::Ready(Ok(frame)) => Some(frame),
            Slot::Ready(Err(panic)) => resume_unwind(panic),
            Slot::Idle | Slot::Asked { .. } | Slot::Closed => unreachable!("the slot was ready"),
        }
    }

    /// Ask for a drawable if none is there, and wait for it once. The slot is
    /// `Ready`, or `Asked` with a wake to come.
    fn wait(&self) -> MutexGuard<'_, Slot<F>> {
        let mut slot = self.shared.lock();
        if matches!(*slot, Slot::Idle) {
            let since = (self.clock)();
            self.shared.waited().asked.start(since);
            *slot = Slot::Asked {
                missed: false,
                since,
            };
            // The thread catches the panics of `get`, so it is there.
            let _ = self.ask.send(());
        }
        let (mut slot, _) = self
            .shared
            .ready
            .wait_timeout_while(slot, WAIT, |slot| {
                matches!(slot, Slot::Asked { missed: false, .. })
            })
            .unwrap_or_else(|e| e.into_inner());
        if let Slot::Asked { missed, .. } = &mut *slot {
            *missed = true;
        }
        slot
    }

    /// Drop a drawable that nobody took. False while a request is not
    /// answered: the surface must not be configured then. A redraw follows
    /// when the answer is there.
    pub(crate) fn release(&self) -> bool {
        let mut slot = self.shared.lock();
        if let Slot::Asked { missed, .. } = &mut *slot {
            *missed = true;
            return false;
        }
        let old = std::mem::replace(&mut *slot, Slot::Idle);
        drop(slot);
        drop(old);
        true
    }
}

impl<F> Drop for Acquirer<F> {
    /// A drawable must go before its surface: wgpu panics otherwise.
    fn drop(&mut self) {
        let old = std::mem::replace(&mut *self.shared.lock(), Slot::Closed);
        drop(old);
    }
}

#[cfg(test)]
mod tests {
    use super::Acquirer;
    use crate::pacing::Wait;
    use std::{
        panic::{catch_unwind, AssertUnwindSafe},
        sync::{
            atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
            mpsc::{channel, Receiver, Sender},
            Arc, Mutex,
        },
        time::{Duration, Instant},
    };

    /// Gives a drawable only when the test sends one.
    struct Display {
        frames: Sender<u32>,
        asked: Arc<AtomicUsize>,
        woken: Receiver<()>,
        acquirer: Acquirer<u32>,
    }

    fn display() -> Display {
        let (frames, next) = channel();
        let next = Mutex::new(next);
        let asked = Arc::new(AtomicUsize::new(0));
        let count = asked.clone();
        let (wake, woken) = channel();
        let acquirer = Acquirer::new(
            move || {
                count.fetch_add(1, SeqCst);
                // So a wait that never ends fails the test and does not hang.
                next.lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(3))
                    .unwrap_or(0)
            },
            move || {
                let _ = wake.send(());
            },
        )
        .unwrap();
        Display {
            frames,
            asked,
            woken,
            acquirer,
        }
    }

    const LONG: Duration = Duration::from_secs(5);

    #[test]
    fn a_drawable_that_is_there_is_taken_at_once() {
        let d = display();
        // The answer needs a thread switch, which can be late on a busy machine.
        d.frames.send(7).unwrap();
        let got = d.acquirer.take().or_else(|| {
            d.woken.recv_timeout(LONG).unwrap();
            d.acquirer.take()
        });
        assert_eq!(got, Some(7));
        assert_eq!(d.asked.load(SeqCst), 1);
    }

    #[test]
    fn a_redraw_goes_on_when_no_drawable_is_there() {
        let d = display();
        let start = Instant::now();
        assert_eq!(d.acquirer.take(), None);
        assert_eq!(d.acquirer.take(), None);
        assert!(start.elapsed() < Duration::from_secs(1));
        assert_eq!(d.asked.load(SeqCst), 1, "one request at a time");
        assert!(d.woken.try_recv().is_err());
    }

    #[test]
    fn a_late_drawable_wakes_once_and_is_not_lost() {
        let d = display();
        assert_eq!(d.acquirer.take(), None);
        assert_eq!(d.acquirer.take(), None);
        d.frames.send(8).unwrap();
        d.woken.recv_timeout(LONG).expect("a wake");
        assert_eq!(d.acquirer.take(), Some(8));
        assert!(d.woken.recv_timeout(Duration::from_millis(50)).is_err());
        assert_eq!(d.asked.load(SeqCst), 1);
    }

    #[test]
    fn redraws_are_put_off_until_the_drawable_is_there() {
        let d = display();
        let left = d.acquirer.put_off().expect("the display has none yet");
        assert!(left > Duration::ZERO && left <= super::PATIENCE);
        assert!(d.acquirer.put_off().is_some());
        d.frames.send(5).unwrap();
        d.woken.recv_timeout(LONG).expect("a wake for the redraw");
        assert_eq!(d.acquirer.put_off(), None);
        assert_eq!(d.acquirer.take(), Some(5));
        assert_eq!(d.asked.load(SeqCst), 1);
    }

    #[test]
    fn a_redraw_is_not_put_off_for_ever() {
        let d = display();
        let left = d.acquirer.put_off().expect("the display has none yet");
        std::thread::sleep(left + Duration::from_millis(20));
        // The redraw runs, without the GPU work.
        assert_eq!(d.acquirer.put_off(), None);
        assert_eq!(d.acquirer.take(), None);
        d.frames.send(6).unwrap();
        d.woken.recv_timeout(LONG).unwrap();
        assert_eq!(d.acquirer.take(), Some(6));
        // The next request has its own time.
        assert!(d.acquirer.put_off().is_some());
        assert_eq!(d.asked.load(SeqCst), 2);
    }

    #[test]
    fn a_redraw_knows_what_the_display_owes() {
        let d = display();
        assert!(matches!(d.acquirer.expect(), Wait::For(_)));
        std::thread::sleep(super::PATIENCE + Duration::from_millis(20));
        assert_eq!(d.acquirer.expect(), Wait::Late);
        d.frames.send(7).unwrap();
        d.woken.recv_timeout(LONG).unwrap();
        assert_eq!(d.acquirer.expect(), Wait::Ready);
        assert_eq!(d.acquirer.take(), Some(7));
    }

    #[test]
    fn a_request_is_waited_for_only_once() {
        let d = display();
        assert_eq!(d.acquirer.take(), None);
        let start = Instant::now();
        for _ in 0..200 {
            assert_eq!(d.acquirer.take(), None);
        }
        assert!(start.elapsed() < 100 * super::WAIT, "{:?}", start.elapsed());
    }

    #[test]
    fn a_taken_drawable_asks_for_no_next_one() {
        let d = display();
        assert_eq!(d.acquirer.take(), None);
        d.frames.send(1).unwrap();
        d.woken.recv_timeout(LONG).unwrap();
        assert_eq!(d.acquirer.take(), Some(1));
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(d.asked.load(SeqCst), 1);
        assert_eq!(d.acquirer.take(), None);
        d.frames.send(2).unwrap();
        d.woken.recv_timeout(LONG).unwrap();
        assert_eq!(d.acquirer.take(), Some(2));
        assert_eq!(d.asked.load(SeqCst), 2);
    }

    #[test]
    fn the_surface_is_not_configured_while_a_request_is_open() {
        let d = display();
        assert!(d.acquirer.release(), "nothing asked yet");
        assert_eq!(d.acquirer.take(), None);
        assert!(!d.acquirer.release());
        d.frames.send(3).unwrap();
        d.woken
            .recv_timeout(LONG)
            .expect("a wake for the change of size");
        assert!(d.acquirer.release());
        // The drawable of the old size is gone.
        assert_eq!(d.acquirer.take(), None);
        d.frames.send(4).unwrap();
        d.woken.recv_timeout(LONG).unwrap();
        assert_eq!(d.acquirer.take(), Some(4));
    }

    /// The thread is still in `wake` when the next request comes, as a thread
    /// that does not get the CPU.
    #[test]
    fn the_time_until_the_thread_runs_is_not_in_the_call() {
        let time = Arc::new(Mutex::new(Instant::now()));
        let start = *time.lock().unwrap();
        let go = |ms| *time.lock().unwrap() += Duration::from_millis(ms);
        let (frames, next) = channel();
        let (called, calls) = channel();
        let (woken, wakes) = channel();
        let (leave, left) = channel::<()>();
        let (next, left) = (Mutex::new(next), Mutex::new(left));
        let clock = time.clone();
        let acquirer = Acquirer::with_clock(
            move || {
                let _ = called.send(());
                // Both end when the test ends, and never on their own.
                next.lock().unwrap().recv().unwrap_or(0)
            },
            move || {
                let _ = woken.send(());
                let _ = left.lock().unwrap().recv();
            },
            Arc::new(move || *clock.lock().unwrap()),
        )
        .unwrap();
        assert_eq!(acquirer.take(), None);
        calls.recv_timeout(LONG).unwrap();
        go(20);
        frames.send(1).unwrap();
        wakes.recv_timeout(LONG).unwrap();
        assert_eq!(acquirer.take(), Some(1));
        let ms = |ms| Duration::from_millis(ms);
        let now = || *time.lock().unwrap();
        assert_eq!(
            (acquirer.waited(now()), acquirer.called(now())),
            (ms(20), ms(20))
        );
        assert_eq!(acquirer.take(), None);
        go(40);
        assert_eq!(
            (acquirer.waited(now()), acquirer.called(now())),
            (ms(60), ms(20))
        );
        leave.send(()).unwrap();
        calls.recv_timeout(LONG).unwrap();
        go(300);
        assert_eq!(
            (acquirer.waited(now()), acquirer.called(now())),
            (ms(360), ms(320))
        );
        frames.send(2).unwrap();
        wakes.recv_timeout(LONG).unwrap();
        go(1000);
        assert_eq!(acquirer.take(), Some(2));
        assert_eq!(
            (acquirer.waited(now()), acquirer.called(now())),
            (ms(360), ms(320))
        );
        assert_eq!(now(), start + ms(1360));
        leave.send(()).unwrap();
    }

    #[test]
    fn a_panic_reaches_the_window_thread() {
        let (wake, woken) = channel();
        let acquirer: Acquirer<u32> = Acquirer::new(
            || panic!("no surface"),
            move || {
                let _ = wake.send(());
            },
        )
        .unwrap();
        let take = || catch_unwind(AssertUnwindSafe(|| acquirer.take()));
        let first = take();
        if matches!(first, Ok(None)) {
            woken.recv_timeout(LONG).unwrap();
            assert!(take().is_err());
        } else {
            assert!(first.is_err());
        }
    }

    #[test]
    fn dropping_it_does_not_wait_for_an_open_request() {
        let d = display();
        assert_eq!(d.acquirer.take(), None);
        let start = Instant::now();
        drop(d.acquirer);
        assert!(start.elapsed() < Duration::from_secs(1));
    }

    /// Notes when it is dropped, as a surface and its drawable do.
    struct Noted(&'static str, Sender<&'static str>);
    impl Drop for Noted {
        fn drop(&mut self) {
            let _ = self.1.send(self.0);
        }
    }

    /// wgpu panics when a drawable is dropped after its surface.
    #[test]
    fn an_unused_drawable_goes_before_its_surface() {
        for late in [false, true] {
            let (note, notes) = channel();
            let (open, gate) = channel::<()>();
            let (wake, woken) = channel();
            let surface = Arc::new(Noted("surface", note.clone()));
            let gate = Mutex::new(gate);
            let acquirer = Acquirer::new(
                {
                    let surface = surface.clone();
                    move || {
                        let _ = gate.lock().unwrap().recv_timeout(Duration::from_secs(3));
                        Noted("drawable", surface.1.clone())
                    }
                },
                move || {
                    let _ = wake.send(());
                },
            )
            .unwrap();
            assert!(acquirer.take().is_none());
            if !late {
                open.send(()).unwrap();
                woken.recv_timeout(LONG).unwrap();
            }
            drop(acquirer);
            drop(surface);
            if late {
                open.send(()).unwrap();
            }
            let order = [(); 2].map(|()| notes.recv_timeout(LONG).unwrap());
            assert_eq!(order, ["drawable", "surface"], "late: {late}");
        }
    }

    /// What the window thread of an app that draws without a pause did.
    #[derive(Debug)]
    struct Run {
        /// The median time from an input to its handling.
        median: Duration,
        layouts: u32,
        frames: u32,
        /// Redraws that ran without a frame: the display was late by more than
        /// `PATIENCE`, as on a machine that stalls.
        late: u32,
        time: Duration,
    }

    /// An event loop without a window, on a display with 30 frames a second.
    /// `waits` gets each drawable on the window thread, as before issue 585.
    fn run_at_30_hz(waits: bool) -> Run {
        enum Event {
            Input(Instant),
            Redraw,
        }
        let start = Instant::now();
        let vsync = move || {
            let frame = Duration::from_nanos(33_333_333);
            let shown = start.elapsed().as_nanos() / frame.as_nanos();
            let next = frame * (shown as u32 + 1);
            std::thread::sleep(next.saturating_sub(start.elapsed()));
        };
        let (events, inbox) = channel();
        // Like winit, many requests make one redraw.
        let asked = Arc::new(AtomicBool::new(false));
        let request_redraw = {
            let (events, asked) = (events.clone(), asked.clone());
            move || {
                if !asked.swap(true, SeqCst) {
                    let _ = events.send(Event::Redraw);
                }
            }
        };
        let input = std::thread::spawn(move || {
            for _ in 0..140 {
                std::thread::sleep(Duration::from_millis(7));
                let _ = events.send(Event::Input(Instant::now()));
            }
        });
        let acquirer = Acquirer::new(vsync, request_redraw.clone()).unwrap();
        let mut put_off = crate::pacing::PutOff::default();
        let (mut waited, mut layouts, mut frames, mut late) = (Vec::new(), 0, 0, 0);
        request_redraw();
        while waited.len() < 140 {
            let sleep = put_off
                .poll(Instant::now(), &request_redraw)
                .unwrap_or(LONG);
            match inbox.recv_timeout(sleep) {
                Ok(Event::Input(sent)) => waited.push(sent.elapsed()),
                Ok(Event::Redraw) => {
                    asked.store(false, SeqCst);
                    if !waits {
                        let expected = acquirer.expect();
                        if put_off.begin(expected, Instant::now()) {
                            continue;
                        }
                        late += u32::from(expected == Wait::Late);
                    }
                    layouts += 1;
                    if waits {
                        vsync();
                        frames += 1;
                    } else if acquirer.take().is_some() {
                        frames += 1;
                    } else {
                        put_off.skipped(Instant::now());
                    }
                    request_redraw();
                }
                Err(_) => {}
            }
        }
        input.join().unwrap();
        waited.sort();
        Run {
            median: waited[waited.len() / 2],
            layouts,
            frames,
            late,
            time: start.elapsed(),
        }
    }

    #[test]
    fn input_does_not_wait_for_a_display_with_30_frames_a_second() {
        let before = std::thread::spawn(|| run_at_30_hz(true));
        let now = run_at_30_hz(false);
        let before = before.join().unwrap();
        println!("waits: {before:?}\nnow: {now:?}");
        // The stand-in shows the fault when the window thread waits.
        assert!(before.median > Duration::from_millis(8), "{before:?}");
        assert!(now.median * 3 < before.median, "{now:?} {before:?}");
        // One layout for each shown frame, and frames go on.
        assert!(now.layouts <= now.frames + now.late + 1, "{now:?}");
        // A late display makes no redraws without a pace.
        assert!(now.late <= now.time.as_millis() as u32 / 16 + 1, "{now:?}");
        assert!(now.frames >= 10, "{now:?}");
    }

    /// The thread with wgpu and a layer without a window. Such a layer always
    /// gives a drawable, so this does not show a wait for the display.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "requires a native GPU; run explicitly, never skip a missing adapter"]
    fn gpu_offscreen_a_layer_gives_drawables_through_the_thread() {
        use objc2::rc::Retained;
        use objc2_quartz_core::CAMetalLayer;

        let layer = CAMetalLayer::new();
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        // SAFETY: the layer lives longer than the surface.
        let surface = unsafe {
            instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(
                Retained::as_ptr(&layer).cast_mut().cast(),
            ))
        }
        .unwrap();
        let surface = Arc::new(surface);
        let (device, queue, mut config) = pollster::block_on(async {
            let adapter = surface_wgpu::Renderer::request(&instance, Some(&surface))
                .await
                .expect("native GPU adapter is required");
            let (device, queue) = adapter
                .request_device(&wgpu::DeviceDescriptor::default(), None)
                .await
                .unwrap();
            let config = surface.get_default_config(&adapter, 64, 64).unwrap();
            (device, queue, config)
        });
        surface.configure(&device, &config);
        let (wake, woken) = channel();
        let drawables = Acquirer::new(
            {
                let surface = surface.clone();
                move || surface.get_current_texture()
            },
            move || {
                let _ = wake.send(());
            },
        )
        .unwrap();
        let next = || loop {
            if let Some(frame) = drawables.take() {
                break frame.unwrap();
            }
            device.poll(wgpu::Maintain::Poll);
            woken.recv_timeout(LONG).expect("a wake for the drawable");
        };
        for size in [64, 64, 96, 128] {
            if config.width != size {
                // Leaves a drawable of the old size behind, or an open request.
                if drawables.take().is_none() {
                    woken.recv_timeout(LONG).unwrap();
                }
                assert!(drawables.release());
                config.width = size;
                surface.configure(&device, &config);
            }
            let frame = next();
            assert_eq!(frame.texture.width(), size);
            queue.submit([]);
            frame.present();
        }
        // Closing the window with a drawable that nobody used.
        if drawables.take().is_none() {
            woken.recv_timeout(LONG).unwrap();
        }
    }
}
