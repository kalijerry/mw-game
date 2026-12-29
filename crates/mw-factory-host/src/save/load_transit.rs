//! 从 `save` 拆出：`load_transit`、`save_state`、`load_state`。

use super::*;

impl Industry {
    /// 保存加工、供电与井口。
    pub fn load_transit(&mut self, store: &mut dyn StateStore) -> Result<(), String> {
        match store.read_state(ITEMS) {
            Ok(Some(bytes)) => {
                if let Err(e) = self
                    .pipes
                    .load_transit(&bytes, |key| self.shop.items().id(key).map(|i| i.0))
                {
                    eprintln!("存档里的物品管线在途状态读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的物品管线在途状态读取失败，已跳过：{e}"),
        }
        match store.read_state(TREES) {
            Ok(Some(bytes)) => {
                if let Err(e) = self
                    .pipes
                    .load_trees(&bytes, |key| self.shop.items().id(key).map(|i| i.0))
                {
                    eprintln!("存档里的分叉管网在途状态读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的分叉管网在途状态读取失败，已跳过：{e}"),
        }
        match store.read_state(FILTERS) {
            Ok(Some(bytes)) => {
                if let Err(e) = self
                    .pipes
                    .load_filters(&bytes, |key| self.shop.items().id(key).map(|i| i.0))
                {
                    eprintln!("存档里的管线入口过滤读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的管线入口过滤读取失败，已跳过：{e}"),
        }
        match store.read_state(LISTS) {
            Ok(Some(bytes)) => {
                if let Err(e) = self
                    .pipes
                    .load_lists(&bytes, |key| self.shop.items().id(key).map(|i| i.0))
                {
                    eprintln!("存档里的分拣名单读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的分拣名单读取失败，已跳过：{e}"),
        }
        match store.read_state(CONTROLLERS) {
            Ok(Some(bytes)) => {
                if let Err(e) = self.load_controllers(&bytes) {
                    eprintln!("存档里的工厂控制器读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的工厂控制器读取失败，已跳过：{e}"),
        }
        match store.read_state(RULES) {
            Ok(Some(bytes)) => {
                if let Err(e) = self.load_rules(&bytes) {
                    eprintln!("存档里的管线规则读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的管线规则读取失败，已跳过：{e}"),
        }
        match store.read_state(LIMITS) {
            Ok(Some(bytes)) => {
                if let Err(e) = self.pipes.load_limits(&bytes) {
                    eprintln!("存档里的管线限量读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的管线限量读取失败，已跳过：{e}"),
        }
        match store.read_state(DRIVES) {
            Ok(Some(bytes)) => {
                if let Err(e) = self.pipes.load_drives(&bytes) {
                    eprintln!("存档里的管线驱动读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的管线驱动读取失败，已跳过：{e}"),
        }
        match store.read_state(NODES) {
            Ok(Some(bytes)) => {
                if let Err(e) = self.pipes.load_nodes(&bytes) {
                    eprintln!("存档里的传输节点读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的传输节点读取失败，已跳过：{e}"),
        }
        match store.read_state(FLIGHTS) {
            Ok(Some(bytes)) => {
                if let Err(e) = self
                    .pipes
                    .load_flights(&bytes, |key| self.shop.items().id(key).map(|i| i.0))
                {
                    eprintln!("存档里的传输节点在途货物读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的传输节点在途货物读取失败，已跳过：{e}"),
        }
        match store.read_state(ROUTES) {
            Ok(Some(bytes)) => {
                if let Err(e) = self
                    .pipes
                    .load_routes(&bytes, |key| self.shop.items().id(key).map(|i| i.0))
                {
                    eprintln!("存档里的调度网读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的调度网读取失败，已跳过：{e}"),
        }
        match store.read_state(COVERS) {
            Ok(Some(bytes)) => {
                if let Err(e) = self
                    .covers
                    .load(&bytes, |key| self.shop.items().id(key).map(|i| i.0))
                {
                    eprintln!("存档里的机器面件读不出，已跳过：{e}");
                }
                self.load_cover_rules();
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的机器面件读取失败，已跳过：{e}"),
        }
        match store.read_state(INLINE) {
            Ok(Some(bytes)) => {
                if let Err(e) = self
                    .inline
                    .load(&bytes, |key| self.shop.items().id(key).map(|i| i.0))
                {
                    eprintln!("存档里的直插方块读不出，已跳过：{e}");
                }
                self.load_inline_rules();
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的直插方块读取失败，已跳过：{e}"),
        }
        self.load_conveyor(store);
        match store.read_state(FLUIDS) {
            Ok(Some(bytes)) => {
                if let Err(e) = self
                    .fluid_pipes
                    .load_transit(&bytes, |key| self.shop.fluid_id(key))
                {
                    eprintln!("存档里的流体管线在途状态读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的流体管线在途状态读取失败，已跳过：{e}"),
        }
        Ok(())
    }

    /// 保存加工、供电与井口。
    pub fn save_state(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let mut failed = self.shop.save_blocks(store);
        if let Some(w) = &self.wells {
            if let Err(e) = w.save(store) {
                failed.push((DOMAIN.to_string(), e));
            }
        }
        failed
            .into_iter()
            .map(|(d, e)| format!("{d}：{e}"))
            .collect()
    }

    /// 采集机器与电力快照供后台编码，同时写出线路与井口等轻量域。
    pub fn save_state_deferred(
        &mut self,
        store: &mut dyn StateStore,
    ) -> (
        Vec<String>,
        mw_machine::MachinesSnapshot,
        mw_machine::PowerSnapshot,
        mw_machine::BlockPages,
    ) {
        let (mut failed, machines, power, pages) = self.shop.save_blocks_deferred(store);
        if let Some(w) = &self.wells {
            if let Err(e) = w.save(store) {
                failed.push((DOMAIN.to_string(), e));
            }
        }
        let failed = failed
            .into_iter()
            .map(|(d, e)| format!("{d}：{e}"))
            .collect();
        (failed, machines, power, pages)
    }

    /// 从存储还原。没存过的域保持原样；读不出的域记在返回值里，工厂不受影响。
    pub fn load_state(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let mut problems = self.shop.load_blocks(store);
        if let Some(w) = &self.wells {
            if let Err(e) = w.load(store) {
                problems.push(format!("{DOMAIN}：{e}"));
            }
        }
        problems
    }
}
