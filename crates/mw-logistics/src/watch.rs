//! Wake-up calls from a store to the lines asleep on it.
//!
//! A line that cannot move anything sleeps until one of its ends changes. The
//! store rings the [`Bell`]s registered on it whenever its contents change, and
//! the bell puts the line's number into the schedule's queue. A line that is
//! awake is never queued, so a busy store pays one atomic load per listener.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

/// Numbers of the lines rung since the schedule last looked, in ring order.
#[derive(Debug, Default)]
pub(crate) struct Queue {
    any: AtomicBool,
    ids: Mutex<Vec<usize>>,
}

impl Queue {
    fn lock(&self) -> MutexGuard<'_, Vec<usize>> {
        self.ids.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn push(&self, id: usize) {
        self.lock().push(id);
        self.any.store(true, Ordering::Release);
    }

    /// Moves the rung numbers onto the end of `out`.
    pub(crate) fn drain_into(&self, out: &mut Vec<usize>) {
        if self.any.swap(false, Ordering::AcqRel) {
            out.append(&mut self.lock());
        }
    }

    /// Looks at the rung numbers without taking them.
    pub(crate) fn peek<R>(&self, read: impl FnOnce(&[usize]) -> R) -> R {
        read(&self.lock())
    }
}

/// One line's entry on the stores it waits for.
#[derive(Debug)]
pub(crate) struct Bell {
    asleep: AtomicBool,
    id: usize,
    queue: Arc<Queue>,
}

impl Bell {
    /// A bell for line `id`, which starts awake.
    pub(crate) fn new(id: usize, queue: &Arc<Queue>) -> Arc<Self> {
        Arc::new(Self {
            asleep: AtomicBool::new(false),
            id,
            queue: queue.clone(),
        })
    }

    pub(crate) fn sleep(&self) {
        self.asleep.store(true, Ordering::Release);
    }

    /// True when this call is the one that woke the line.
    pub(crate) fn wake(&self) -> bool {
        self.asleep.load(Ordering::Acquire) && self.asleep.swap(false, Ordering::AcqRel)
    }
}

/// The bells registered on one store. It is wiring, not contents: a copy of the
/// store starts without any, and two stores compare equal whoever listens.
#[derive(Default)]
pub(crate) struct Watchers(Vec<Arc<Bell>>);

impl Watchers {
    /// Registers a bell and forgets those whose schedule is gone.
    pub(crate) fn add(&mut self, bell: Arc<Bell>) {
        self.0.retain(|b| Arc::strong_count(b) > 1);
        self.0.push(bell);
    }

    /// Tells every sleeping line that the store changed.
    pub(crate) fn ring(&self) {
        for bell in &self.0 {
            if bell.wake() {
                bell.queue.push(bell.id);
            }
        }
    }
}

impl Clone for Watchers {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl PartialEq for Watchers {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Watchers {}

impl std::fmt::Debug for Watchers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} watchers", self.0.len())
    }
}
