//! Slow work on its own threads, which never outlives the library.
//!
//! Godot unloads the library as the game closes. A thread that still ran its code would crash the
//! game, so [`stop_all`] waits for every thread first.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

use godot::global::godot_error;

/// Tells work that nobody wants its result any more.
#[derive(Clone, Default)]
pub struct Stop(Arc<AtomicBool>);

impl Stop {
    /// `None` once the work should end. Long loops ask this with `?`.
    pub fn check(&self) -> Option<()> {
        (!self.0.load(Ordering::Relaxed)).then_some(())
    }

    fn now(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// Every thread that may still run.
static THREADS: Mutex<Vec<(Stop, JoinHandle<()>)>> = Mutex::new(Vec::new());

/// Work on another thread. Dropping it tells the work to stop.
pub struct Job<T> {
    receive: Receiver<T>,
    stop: Stop,
}

impl<T: Send + 'static> Job<T> {
    /// The work returns `None` only if it was told to stop.
    pub fn start(work: impl FnOnce(&Stop) -> Option<T> + Send + 'static) -> Self {
        let (send, receive) = channel();
        let stop = Stop::default();
        let own = stop.clone();
        let started = thread::Builder::new().spawn(move || {
            if let Some(done) = work(&own) {
                // Nobody listens any more if something else was asked for in the meantime.
                let _ = send.send(done);
            }
        });
        match started {
            Ok(handle) => {
                let mut threads = THREADS.lock().unwrap_or_else(PoisonError::into_inner);
                threads.retain(|(_, handle)| !handle.is_finished());
                threads.push((stop.clone(), handle));
            }
            // The sender is gone, so `take` reports that the work failed.
            Err(why) => godot_error!("No thread for the planet: {why}"),
        }
        Self { receive, stop }
    }
}

impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.stop.now();
    }
}

/// Takes the result once it is there. `None` while there is nothing to take, `Some(None)` if the
/// work failed.
pub fn take<T>(job: &mut Option<Job<T>>) -> Option<Option<T>> {
    let done = match job.as_ref()?.receive.try_recv() {
        Ok(done) => Some(done),
        Err(TryRecvError::Disconnected) => None,
        Err(TryRecvError::Empty) => return None,
    };
    *job = None;
    Some(done)
}

/// Stops all work and waits until its threads have ended.
pub fn stop_all() {
    let threads = std::mem::take(&mut *THREADS.lock().unwrap_or_else(PoisonError::into_inner));
    for (stop, _) in &threads {
        stop.now();
    }
    for (_, handle) in threads {
        // Work that panicked has ended too, and Godot has already shown why.
        let _ = handle.join();
    }
}
