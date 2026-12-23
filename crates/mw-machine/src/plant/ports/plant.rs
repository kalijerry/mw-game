//! `Plant` integration helpers for non-exposing item ports.
use super::super::{read_lock, write_lock, Notice, Plant};
use super::{apply_deltas, PortHandle};

impl Plant {
    pub(crate) fn item_port(&self, index: usize) -> Option<(PortHandle, Notice)> {
        let cell = self.machines.get(&index)?;
        self.publish_resident(index);
        self.parallel.publish(index);
        let handle = self.ports.get_or_create(index, &read_lock(cell));
        Some((handle, self.watches.notice(index)))
    }

    pub(in crate::plant) fn flush_port(&self, index: usize) -> bool {
        let Some(handle) = self.ports.get(index) else {
            return false;
        };
        if !handle.has_pending() {
            return false;
        }
        self.publish_resident(index);
        self.parallel.publish(index);
        let (given, taken) = handle.take_deltas();
        if given.is_empty() && taken.is_empty() {
            return false;
        }
        let cell = if self.parallel.cells.len() == self.next_id {
            &self.parallel.cells[index]
        } else {
            &self.machines[&index]
        };
        apply_deltas(&mut write_lock(cell), given, taken);
        true
    }

    pub(in crate::plant) fn flush_port_dirty(&self, index: usize) {
        if let Some(handle) = self.ports.get(index) {
            let (given, taken) = handle.take_deltas();
            if !given.is_empty() || !taken.is_empty() {
                apply_deltas(&mut write_lock(&self.machines[&index]), given, taken);
            }
            handle.mark_dirty();
        }
    }

    pub(in crate::plant) fn retire_port(
        &self,
        index: usize,
        machine: &mut crate::machine::Machine,
    ) {
        if let Some(handle) = self.ports.remove(index) {
            let (given, taken) = handle.retire();
            apply_deltas(machine, given, taken);
        }
    }

    pub(in crate::plant) fn flush_ports(&mut self) -> bool {
        let ports = self.ports.snapshot();
        if ports.is_empty() {
            return false;
        }
        let mut changed = false;
        for (id, handle) in ports {
            if !handle.has_pending() {
                continue;
            }
            if !changed {
                self.close_resident();
                self.parallel.invalidate();
                changed = true;
            }
            let (given, taken) = handle.take_deltas();
            if let Some(cell) = self.machines.get(&id) {
                apply_deltas(&mut write_lock(cell), given, taken);
            }
        }
        changed
    }

    pub(in crate::plant) fn refresh_ports(&self) {
        let ports = self.ports.snapshot();
        if ports.is_empty() {
            return;
        }
        for (id, handle) in ports {
            if let Some(cell) = self.machines.get(&id) {
                self.publish_resident(id);
                self.parallel.publish(id);
                handle.refresh(&read_lock(cell));
            }
        }
    }

    /// Synchronize non-exposing item ports with their owning machines.
    ///
    /// Flushes any pending pipe transfers into machines and refreshes port
    /// mirrors after direct [`Self::machine_mut`] edits.
    pub fn sync_ports(&mut self) {
        self.flush_ports();
        self.refresh_ports();
    }
}
