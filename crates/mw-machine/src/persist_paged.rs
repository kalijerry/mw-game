//! Paged saving of the machine and power domains, one page per region of space.

use crate::factory::Factory;
use crate::persist::{MachinesSave, MACHINES_DOMAIN};
use crate::persist_power::{PowerSave, POWER_DOMAIN};
use crate::persist_snap::{MachinesSnapshot, PowerSnapshot};
use mw_save::paged::PageLedger;
use mw_save::paged_entries::{read_entries, write_entries};
use mw_save::{Persist, SaveError, StateStore};
use mw_world::BlockPos;
use std::sync::Arc;

/// What was last written to or read from the paged block domains. The owner of
/// the factory keeps one next to it, so unchanged pages are not rewritten.
#[derive(Default)]
pub struct BlockPages {
    machines: PageLedger,
    power: PageLedger,
}

fn save(
    store: &mut dyn StateStore,
    domain: &str,
    entries: Vec<(BlockPos, Vec<u8>)>,
    ledger: &mut PageLedger,
    failed: &mut Vec<(String, SaveError)>,
) {
    if let Err(e) = write_entries(store, domain, entries, ledger) {
        failed.push((domain.to_string(), e));
    }
}

fn load(
    store: &mut dyn StateStore,
    item: &mut dyn Persist,
    ledger: &mut PageLedger,
    problems: &mut Vec<String>,
) {
    let domain = item.domain();
    let result = read_entries(store, domain, ledger).map_err(|e| e.to_string());
    match result {
        Ok(None) => {}
        Ok(Some(bytes)) => {
            if let Err(e) = item.load_state(&bytes) {
                problems.push(format!("{domain}：{e}"));
            }
        }
        Err(e) => problems.push(format!("{domain}：{e}")),
    }
}

impl BlockPages {
    /// Writes the machine domain. Returns the domains that failed.
    pub fn save_machines(
        &mut self,
        store: &mut dyn StateStore,
        save_of: &MachinesSave,
    ) -> Vec<(String, SaveError)> {
        let mut failed = Vec::new();
        let entries = save_of.entries();
        save(
            store,
            MACHINES_DOMAIN,
            entries,
            &mut self.machines,
            &mut failed,
        );
        failed
    }

    /// Writes the power domain. Returns the domains that failed.
    pub fn save_power(
        &mut self,
        store: &mut dyn StateStore,
        save_of: &PowerSave,
    ) -> Vec<(String, SaveError)> {
        let mut failed = Vec::new();
        let entries = save_of.entries();
        save(store, POWER_DOMAIN, entries, &mut self.power, &mut failed);
        failed
    }

    /// 在模拟线程采集机器快照，供后台线程调用 [`Self::write_machines_snapshot`] 编码落盘。
    pub fn snapshot_machines(&self, factory: &Factory, names: Arc<[String]>) -> MachinesSnapshot {
        MachinesSnapshot::capture(factory, names)
    }

    /// 在模拟线程采集电力快照，供后台线程调用 [`Self::write_power_snapshot`] 编码落盘。
    pub fn snapshot_power(&self, factory: &Factory) -> PowerSnapshot {
        PowerSnapshot::capture(factory)
    }

    /// 将 [`MachinesSnapshot`] 直接按页编码并写入存储，返回失败的域。
    pub fn write_machines_snapshot(
        &mut self,
        store: &mut dyn StateStore,
        snap: MachinesSnapshot,
    ) -> Vec<(String, SaveError)> {
        match snap.write(store, &mut self.machines) {
            Ok(()) => Vec::new(),
            Err(e) => vec![(MACHINES_DOMAIN.to_string(), e)],
        }
    }

    /// 将 [`PowerSnapshot`] 直接按页编码并写入存储，返回失败的域。
    pub fn write_power_snapshot(
        &mut self,
        store: &mut dyn StateStore,
        snap: PowerSnapshot,
    ) -> Vec<(String, SaveError)> {
        match snap.write(store, &mut self.power) {
            Ok(()) => Vec::new(),
            Err(e) => vec![(POWER_DOMAIN.to_string(), e)],
        }
    }

    /// Reads the machine domain, paged or whole. Returns problem descriptions.
    pub fn load_machines(
        &mut self,
        store: &mut dyn StateStore,
        into: &mut MachinesSave,
    ) -> Vec<String> {
        let mut problems = Vec::new();
        load(store, into, &mut self.machines, &mut problems);
        problems
    }

    /// Reads the power domain, paged or whole. Returns problem descriptions.
    pub fn load_power(&mut self, store: &mut dyn StateStore, into: &mut PowerSave) -> Vec<String> {
        let mut problems = Vec::new();
        load(store, into, &mut self.power, &mut problems);
        problems
    }
}
