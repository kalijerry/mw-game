//! 旧一级储罐的单罐记录与分格结构的接管边界。

use crate::{domains::PROCESS_SITES, FactoryState};
use mw_save::StateStore;

impl FactoryState {
    pub(crate) fn restore_process_sites(&mut self, store: &mut dyn StateStore) {
        let restored = store
            .read_state(PROCESS_SITES)
            .map_err(|e| e.to_string())
            .and_then(|bytes| bytes.map_or(Ok(()), |b| self.process.load(&b)));
        match restored {
            Ok(()) => self.tanks.enable_legacy_t1_adoption(),
            Err(e) => eprintln!("存档里的工艺结构状态读不出，已跳过：{e}"),
        }
    }

    pub(crate) fn adopt_legacy_t1_tanks(&mut self) {
        let structures = &self.structures;
        let process = &mut self.process;
        self.tanks.adopt_legacy_t1(|pos, fluid, amount| {
            process.adopt_legacy_t1(structures.blueprint_id(pos), pos, fluid, amount)
        });
    }
}
