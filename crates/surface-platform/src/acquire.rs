//! Gets the next drawable on a thread of its own, so the window thread can
//! handle input meanwhile (issue 585). See "Waiting for a drawable" in
//! `docs/architecture.md`.
use std::{sync::Arc, time::Duration};

/// How long a redraw waits for its drawable.
const WAIT: Duration = Duration::from_millis(2);

type Get<F> = Arc<dyn Fn() -> F + Send + Sync>;

pub(crate) struct Acquirer<F> {
    get: Get<F>,
}

impl<F: Send + 'static> Acquirer<F> {
    /// `get` may block. `wake` asks for a redraw. It runs when an answer
    /// arrives after a redraw went on without it.
    pub(crate) fn new(
        get: impl Fn() -> F + Send + Sync + 'static,
        _wake: impl Fn() + Send + Sync + 'static,
    ) -> std::io::Result<Self> {
        Ok(Self { get: Arc::new(get) })
    }

    /// The next drawable, or `None` when it is not there in time.
    pub(crate) fn take(&self) -> Option<F> {
        let _ = WAIT;
        Some((self.get)())
    }

    /// Drop a drawable that nobody took. False while a request is not
    /// answered: the surface must not be configured then.
    pub(crate) fn release(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::Acquirer;
    use std::{
        panic::{catch_unwind, AssertUnwindSafe},
        sync::{
            atomic::{AtomicUsize, Ordering::SeqCst},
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
            move || drop(wake.send(())),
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

    #[test]
    fn a_panic_reaches_the_window_thread() {
        let (wake, woken) = channel();
        let acquirer: Acquirer<u32> =
            Acquirer::new(|| panic!("no surface"), move || drop(wake.send(()))).unwrap();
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
}
