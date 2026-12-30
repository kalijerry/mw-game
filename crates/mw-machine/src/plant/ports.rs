//! Non-exposing item port handles for logistics faces.
//!
//! A [`PortHandle`] only mediates item I/O (`give`, `take`, `take_any`, `held`,
//! `takeable`, `peek`) and side-mode filtering against a mirrored [`PortState`].
//! It never holds a `Weak<RwLock<Machine>>`, never lets callers touch orders,
//! batches, gates, or power ports, and never sets `Plant`'s `exposed` flag.
mod deltas;
mod plant;
use super::{read_lock, write_lock, Notice};
use crate::face_tools::FaceConfig;
use crate::inventory::Inventory;
use crate::machine::Machine;
use crate::recipe::ItemId;
use deltas::DeltaBuf;
use mw_logistics::supply::{Stock, SupplyWatch};
use mw_logistics::Stack;
pub(super) use plant::Ports;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
mod take_any;

/// Machine ids whose port has transfers to apply or a mirror to renew, in
/// arrival order. An id is queued when either flag turns on, so a step only
/// visits ports that something touched.
#[derive(Default)]
struct Queue(Mutex<Vec<usize>>);

impl Queue {
    fn push(&self, id: usize) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).push(id);
    }

    fn drain(&self) -> Vec<usize> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

type Deltas = (DeltaBuf, DeltaBuf);

struct PortState {
    alive: bool,
    input: Inventory,
    output: Inventory,
    faces: u16,
    allowed_inputs: Option<Arc<[ItemId]>>,
    given: DeltaBuf,
    taken: DeltaBuf,
}

impl PortState {
    fn from_machine(machine: &Machine) -> Self {
        Self {
            alive: true,
            input: machine.input.clone(),
            output: machine.output.clone(),
            faces: machine.faces(),
            allowed_inputs: machine.allowed_inputs.clone(),
            given: DeltaBuf::Empty,
            taken: DeltaBuf::Empty,
        }
    }

    fn output_open(&self, side: Option<usize>) -> bool {
        side.is_none_or(|side| FaceConfig::from_faces(self.faces).can_output(side))
    }

    fn take_deltas(&mut self) -> Deltas {
        (self.given.take(), self.taken.take())
    }
}

/// Scoped, non-exposing handle to a machine's item port mirror.
#[derive(Clone)]
pub(crate) struct PortHandle(Arc<Port>);

struct Port {
    id: usize,
    queue: Arc<Queue>,
    state: RwLock<PortState>,
    pending: AtomicBool,
    dirty: AtomicBool,
    /// Renewals of the mirror: the only thing that makes an empty output give again.
    supply: Stock,
}

impl PortHandle {
    fn new(id: usize, queue: &Arc<Queue>, machine: &Machine) -> Self {
        Self(Arc::new(Port {
            id,
            queue: queue.clone(),
            state: RwLock::new(PortState::from_machine(machine)),
            pending: AtomicBool::new(false),
            dirty: AtomicBool::new(false),
            supply: Stock::default(),
        }))
    }

    fn mark_pending(&self) {
        if !self.0.pending.swap(true, Ordering::AcqRel) {
            self.0.queue.push(self.0.id);
        }
    }

    pub(super) fn has_pending(&self) -> bool {
        self.0.pending.load(Ordering::Acquire)
    }

    pub(super) fn has_dirty(&self) -> bool {
        self.0.dirty.load(Ordering::Acquire)
    }

    pub(super) fn take_deltas(&self) -> Deltas {
        if !self.has_pending() {
            return (DeltaBuf::Empty, DeltaBuf::Empty);
        }
        let mut s = write_lock(&self.0.state);
        self.0.pending.store(false, Ordering::Release);
        s.take_deltas()
    }

    pub(super) fn mark_dirty(&self) {
        if !self.0.dirty.swap(true, Ordering::AcqRel) {
            self.0.queue.push(self.0.id);
        }
    }

    pub(crate) fn supply(&self) -> SupplyWatch {
        self.0.supply.watch()
    }

    pub(super) fn retire(&self) -> Deltas {
        let mut s = write_lock(&self.0.state);
        s.alive = false;
        self.0.pending.store(false, Ordering::Release);
        self.0.dirty.store(false, Ordering::Release);
        s.take_deltas()
    }

    pub(super) fn refresh(&self, machine: &Machine) {
        let mut s = write_lock(&self.0.state);
        if s.alive && s.given.is_empty() && s.taken.is_empty() {
            s.input.copy_from(&machine.input);
            s.output.copy_from(&machine.output);
            s.faces = machine.faces();
            s.allowed_inputs = machine.allowed_inputs.clone();
            self.0.dirty.store(false, Ordering::Release);
            // 产物槽全空时取不出东西，不必惊动等货的管线。
            if s.output.stock().next().is_some() {
                self.0.supply.note();
            }
        } else if s.alive {
            // Transfers still wait to be applied. The next flush applies them
            // and renews the mirror; until then the port refuses more.
            self.mark_dirty();
        }
    }

    pub(crate) fn give(&self, side: Option<usize>, stack: Stack, notice: &Notice) -> u32 {
        if self.has_dirty() {
            return 0;
        }
        let mut s = write_lock(&self.0.state);
        if !s.alive {
            return 0;
        }
        let allowed = s.allowed_inputs.as_deref();
        let count = if let Some(side) = side {
            let config = FaceConfig {
                filter_to_recipe: allowed.is_some(),
                ..FaceConfig::from_faces(s.faces)
            };
            config.accepts_input_amount(
                side,
                stack.item,
                s.input.count(stack.item),
                stack.count,
                allowed,
            )
        } else if crate::recipe_filter::allows_item(allowed, stack.item) {
            stack.count
        } else {
            0
        };
        if count == 0 {
            return 0;
        }
        let n = s.input.insert(stack.item, count);
        if n > 0 {
            s.given.push(stack.item, n);
            self.mark_pending();
            drop(s);
            notice.changed();
        }
        n
    }

    pub(crate) fn take(
        &self,
        side: Option<usize>,
        max: u32,
        catalog_end: ItemId,
        outputs: &[ItemId],
        filter: &dyn Fn(ItemId) -> bool,
        notice: &Notice,
    ) -> Option<Stack> {
        if self.has_dirty() {
            return None;
        }
        let mut s = write_lock(&self.0.state);
        if !s.alive || !s.output_open(side) {
            return None;
        }
        for item in (0..catalog_end)
            .chain(outputs.iter().copied())
            .filter(|&i| filter(i))
        {
            let count = s.output.extract(item, max);
            if count > 0 {
                s.taken.push(item, count);
                self.mark_pending();
                drop(s);
                notice.changed();
                return Some(Stack { item, count });
            }
        }
        None
    }
}
