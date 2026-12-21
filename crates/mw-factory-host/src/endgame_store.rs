//! 终局设备与分层储能塔的存读档。

use crate::domains::{ENDGAME_SITE, VAULT_TOWER};
use crate::FactoryState;
use mw_save::StateStore;

impl FactoryState {
    pub(crate) fn load_endgame(&mut self, store: &mut dyn StateStore) {
        match store.read_state(ENDGAME_SITE) {
            Ok(Some(bytes)) => {
                if let Err(e) = self.endgame.load(&bytes) {
                    eprintln!("存档里的终局设备状态读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的终局设备状态读取失败，已跳过：{e}"),
        }
        match store.read_state(VAULT_TOWER) {
            Ok(Some(bytes)) => {
                if let Err(e) = self.vault_towers.load(&bytes) {
                    eprintln!("存档里的储能塔状态读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的储能塔状态读取失败，已跳过：{e}"),
        }
    }

    pub(crate) fn save_endgame(&self, store: &mut dyn StateStore, failed: &mut Vec<String>) {
        let endgame = self.endgame.save(&self.industry.shop.factory);
        if let Err(e) = store.write_state(ENDGAME_SITE, &endgame) {
            failed.push(format!("{ENDGAME_SITE}：{e}"));
        }
        let towers = self.vault_towers.save(&self.industry.shop.factory);
        if let Err(e) = store.write_state(VAULT_TOWER, &towers) {
            failed.push(format!("{VAULT_TOWER}：{e}"));
        }
    }
}
