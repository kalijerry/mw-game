//! Non-exposing item port handles for logistics faces.
//!
//! A [`PortHandle`] only mediates item I/O (`give`, `take`, `take_any`, `held`,
//! `takeable`, `peek`) and side-mode filtering against a mirrored [`PortState`].
//! It never holds a `Weak<RwLock<Machine>>`, never lets callers touch orders,
//! batches, gates, or power ports, and never sets `Plant`'s `exposed` flag.
mod plant;
use super::{read_lock, write_lock, Notice};
use crate::face_mode::FaceMode;
use crate::inventory::Inventory;
use crate::machine::Machine;
use crate::recipe::ItemId;
use mw_logistics::Stack;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

type Deltas = (Vec<(ItemId, u32)>, Vec<(ItemId, u32)>);

struct PortState {
    alive: bool,
    dirty: bool,
    input: Inventory,
    output: Inventory,
    faces: u16,
    given: Vec<(ItemId, u32)>,
    taken: Vec<(ItemId, u32)>,
}

impl PortState {
    fn from_machine(machine: &Machine) -> Self {
        Self {
            alive: true,
            dirty: false,
            input: machine.input.clone(),
            output: machine.output.clone(),
            faces: machine.faces(),
            given: Vec::new(),
            taken: Vec::new(),
        }
    }

    fn open(&self, side: Option<usize>, out: bool) -> bool {
        let Some(side) = side else { return true };
        let mode = FaceMode::of(self.faces, side);
        if out {
            mode.gives()
        } else {
            mode.accepts()
        }
    }

    fn record_delta(list: &mut Vec<(ItemId, u32)>, item: ItemId, count: u32) {
        if let Some(entry) = list.iter_mut().find(|(id, _)| *id == item) {
            entry.1 = entry.1.saturating_add(count);
        } else {
            list.push((item, count));
        }
    }

    fn take_deltas(&mut self) -> Deltas {
        (
            std::mem::take(&mut self.given),
            std::mem::take(&mut self.taken),
        )
    }

    fn refresh(&mut self, machine: &Machine) {
        self.input = machine.input.clone();
        self.output = machine.output.clone();
        self.faces = machine.faces();
        self.dirty = false;
    }
}

/// Scoped, non-exposing handle to a machine's item port mirror.
#[derive(Clone)]
pub(crate) struct PortHandle {
    state: Arc<RwLock<PortState>>,
    pending: Arc<AtomicBool>,
}

impl PortHandle {
    fn new(machine: &Machine) -> Self {
        Self {
            state: Arc::new(RwLock::new(PortState::from_machine(machine))),
            pending: Arc::new(AtomicBool::new(false)),
        }
    }

    pub(super) fn has_pending(&self) -> bool {
        self.pending.load(Ordering::Acquire)
    }

    pub(super) fn take_deltas(&self) -> Deltas {
        if !self.has_pending() {
            return (Vec::new(), Vec::new());
        }
        let mut s = write_lock(&self.state);
        self.pending.store(false, Ordering::Release);
        s.take_deltas()
    }

    pub(super) fn mark_dirty(&self) {
        write_lock(&self.state).dirty = true;
    }

    pub(super) fn retire(&self) -> Deltas {
        let mut s = write_lock(&self.state);
        s.alive = false;
        self.pending.store(false, Ordering::Release);
        s.take_deltas()
    }

    pub(super) fn refresh(&self, machine: &Machine) {
        let mut s = write_lock(&self.state);
        if s.alive && s.given.is_empty() && s.taken.is_empty() {
            s.refresh(machine);
        }
    }

    pub(crate) fn give(&self, side: Option<usize>, stack: Stack, notice: &Notice) -> u32 {
        let mut s = write_lock(&self.state);
        if !s.alive || !s.open(side, false) {
            return 0;
        }
        let n = s.input.insert(stack.item, stack.count);
        if n > 0 {
            PortState::record_delta(&mut s.given, stack.item, n);
            self.pending.store(true, Ordering::Release);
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
        let mut s = write_lock(&self.state);
        if !s.alive || !s.open(side, true) {
            return None;
        }
        let priority = (0..catalog_end).chain(outputs.iter().copied());
        for item in priority.filter(|&i| filter(i)) {
            let count = s.output.extract(item, max);
            if count > 0 {
                PortState::record_delta(&mut s.taken, item, count);
                self.pending.store(true, Ordering::Release);
                drop(s);
                notice.changed();
                return Some(Stack { item, count });
            }
        }
        None
    }

    pub(crate) fn take_any(
        &self,
        side: Option<usize>,
        max: u32,
        catalog_end: ItemId,
        outputs: &[ItemId],
        notice: &Notice,
    ) -> Option<Stack> {
        if catalog_end == 0 {
            return self.take(side, max, catalog_end, outputs, &|_| true, notice);
        }
        let mut s = write_lock(&self.state);
        if !s.alive || !s.open(side, true) {
            return None;
        }
        let (item, count) = s.output.take_first(catalog_end, max)?;
        PortState::record_delta(&mut s.taken, item, count);
        self.pending.store(true, Ordering::Release);
        drop(s);
        notice.changed();
        Some(Stack { item, count })
    }

    pub(crate) fn held(&self, item: ItemId) -> Option<u32> {
        let s = read_lock(&self.state);
        s.alive.then(|| s.input.count(item))
    }

    pub(crate) fn takeable(&self, side: Option<usize>, item: ItemId) -> Option<u32> {
        let s = read_lock(&self.state);
        s.alive.then(|| {
            if s.open(side, true) {
                s.output.count(item)
            } else {
                0
            }
        })
    }

    pub(crate) fn peek(
        &self,
        side: Option<usize>,
        catalog_end: ItemId,
        outputs: &[ItemId],
        filter: &dyn Fn(ItemId) -> bool,
    ) -> Option<Stack> {
        let s = read_lock(&self.state);
        if !s.alive || !s.open(side, true) {
            return None;
        }
        (0..catalog_end)
            .chain(outputs.iter().copied())
            .filter(|&i| filter(i))
            .map(|item| Stack {
                item,
                count: s.output.count(item),
            })
            .find(|st| st.count > 0)
    }
}

/// Per-plant registry of non-exposing item ports.
///
/// The map lock is never held while locking any `PortState` or `Machine`, and
/// `PortState` is never held while locking any `Machine`, preventing deadlocks.
#[derive(Default)]
pub(super) struct Ports {
    active: AtomicBool,
    map: RwLock<BTreeMap<usize, PortHandle>>,
}

impl Ports {
    pub(super) fn is_empty(&self) -> bool {
        !self.active.load(Ordering::Acquire)
    }

    pub(super) fn get_or_create(&self, id: usize, machine: &Machine) -> PortHandle {
        if let Some(existing) = read_lock(&self.map).get(&id).cloned() {
            return existing;
        }
        let handle = PortHandle::new(machine);
        let mut map = write_lock(&self.map);
        let entry = map.entry(id).or_insert(handle).clone();
        self.active.store(!map.is_empty(), Ordering::Release);
        entry
    }

    pub(super) fn get(&self, id: usize) -> Option<PortHandle> {
        if self.is_empty() {
            return None;
        }
        read_lock(&self.map).get(&id).cloned()
    }

    pub(super) fn snapshot(&self) -> Vec<(usize, PortHandle)> {
        if self.is_empty() {
            return Vec::new();
        }
        read_lock(&self.map)
            .iter()
            .map(|(&id, h)| (id, h.clone()))
            .collect()
    }

    pub(super) fn remove(&self, id: usize) -> Option<PortHandle> {
        if self.is_empty() {
            return None;
        }
        let mut map = write_lock(&self.map);
        let removed = map.remove(&id);
        self.active.store(!map.is_empty(), Ordering::Release);
        removed
    }
}

pub(super) fn apply_deltas(
    machine: &mut Machine,
    given: Vec<(ItemId, u32)>,
    taken: Vec<(ItemId, u32)>,
) {
    for (item, count) in given {
        machine.input.insert(item, count);
    }
    for (item, count) in taken {
        machine.output.extract(item, count);
    }
}
