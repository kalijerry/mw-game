//! 从 `net` 拆出：`load_state`、`load_cards`、`load_orders` 等。

use super::*;

impl VaultNet {
    /// 读回全部库网存档域，返回读不出的域。
    pub fn load_state(&mut self, store: &mut dyn StateStore, items: &ItemRegistry) -> Vec<String> {
        let mut failed = Vec::new();
        if let Err(e) = self.load_racks(store, items) {
            failed.push(format!("{RACKS_DOMAIN}：{e}"));
        }
        if let Err(e) = self.load_cards(store) {
            failed.push(format!("{CARDS_DOMAIN}：{e}"));
        }
        if let Err(e) = self.load_orders(store, items) {
            failed.push(format!("{ORDERS_DOMAIN}：{e}"));
        }
        if let Err(e) = self.load_keeps(store, items) {
            failed.push(format!("{KEEP_DOMAIN}：{e}"));
        }
        if let Err(e) = self.load_ports(store, items) {
            failed.push(format!("{PORTS_DOMAIN}：{e}"));
        }
        self.load_supply(store, items, &mut failed);
        self.load_signals(store, items, &mut failed);
        self.load_pockets(store, &mut failed);
        self.suspects.mark_all();
        let cuts = store.read_state(CUTS_DOMAIN).map_err(|e| e.to_string());
        if let Err(e) = cuts.and_then(|b| b.map_or(Ok(()), |b| self.network.load_cuts(&b))) {
            failed.push(format!("{CUTS_DOMAIN}：{e}"));
        }
        if let Err(e) = self.load_pending(items, store) {
            failed.push(e);
        }
        if let Err(e) = self.load_cabinets(store) {
            failed.push(format!("机柜：{e}"));
        }
        failed
    }

    pub(super) fn load_cards(&mut self, store: &mut dyn StateStore) -> Result<(), String> {
        if let Some(bytes) = store.read_state(CARDS_DOMAIN).map_err(|e| e.to_string())? {
            self.providers = Providers::load(&bytes)?;
        }
        Ok(())
    }

    pub(super) fn load_orders(
        &mut self,
        store: &mut dyn StateStore,
        items: &ItemRegistry,
    ) -> Result<(), String> {
        if let Some(bytes) = store.read_state(ORDERS_DOMAIN).map_err(|e| e.to_string())? {
            self.orders = order::Orders::load(&bytes, items)?;
        }
        Ok(())
    }

    pub(super) fn load_keeps(
        &mut self,
        store: &mut dyn StateStore,
        items: &ItemRegistry,
    ) -> Result<(), String> {
        if let Some(bytes) = store.read_state(KEEP_DOMAIN).map_err(|e| e.to_string())? {
            self.keeps = crate::keep::Keeps::load(&bytes, items)?;
        }
        Ok(())
    }

    pub(super) fn load_ports(
        &mut self,
        store: &mut dyn StateStore,
        items: &ItemRegistry,
    ) -> Result<(), String> {
        if let Some(bytes) = store.read_state(PORTS_DOMAIN).map_err(|e| e.to_string())? {
            self.ports = crate::ports::Ports::load(&bytes, items)?;
        }
        Ok(())
    }

    /// 按代提交的存储里盘架分页保存，一页覆盖一小片空间；其他存储整域写。
    pub(super) fn save_racks(
        &mut self,
        store: &mut dyn StateStore,
        items: &ItemRegistry,
    ) -> Result<(), mw_save::SaveError> {
        if !store.immutable_generations() {
            let bytes = self.network.racks().save(&name_of(items));
            return store.write_state(RACKS_DOMAIN, &bytes);
        }
        let entries = self.network.racks().entries(&name_of(items));
        write_entries(store, RACKS_DOMAIN, entries, &mut self.pages).map(|_| ())
    }

    pub(super) fn load_racks(
        &mut self,
        store: &mut dyn StateStore,
        items: &ItemRegistry,
    ) -> Result<(), String> {
        let text = |e: mw_save::SaveError| e.to_string();
        let Some(mut bytes) = store.read_state(RACKS_DOMAIN).map_err(text)? else {
            return Ok(());
        };
        let paged = is_page_directory(&bytes);
        if paged {
            let read = read_entries(store, RACKS_DOMAIN, &mut self.pages).map_err(text)?;
            bytes = read.ok_or("目录读取后消失")?;
        }
        let key_of = |n: &str| items.id(n).map(|i| i.0);
        let racks = self.network.racks();
        let dropped = if paged {
            racks.load_entries(&decode_entries(&bytes)?, &key_of)?
        } else {
            racks.load(&bytes, &key_of)?
        };
        if dropped > 0 {
            eprintln!("库网存档里有 {dropped} 项物品当前不存在，已丢弃");
        }
        Ok(())
    }
}
