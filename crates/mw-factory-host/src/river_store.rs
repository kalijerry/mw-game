//! 河坝水电的存档域。

use crate::FactoryState;
use mw_save::StateStore;

/// 河坝水电站的状态域；没有它按没有水电站读入。
const RIVER: &str = "workshop_river";

impl FactoryState {
    pub(crate) fn load_river(&mut self, store: &mut dyn StateStore) {
        match store.read_state(RIVER) {
            Ok(Some(bytes)) => {
                if let Err(e) = self.river.load(&bytes) {
                    eprintln!("存档里的河坝水电状态读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的河坝水电状态读取失败，已跳过：{e}"),
        }
    }

    pub(crate) fn save_river(&self, store: &mut dyn StateStore, failed: &mut Vec<String>) {
        if let Err(e) = store.write_state(RIVER, &self.river.save()) {
            failed.push(format!("{RIVER}：{e}"));
        }
    }
}
