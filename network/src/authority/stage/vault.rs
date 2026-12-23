//! 库网布景。

use super::Scene;
use anyhow::{Context, Result};
use mw_coord::Coord;

impl Scene<'_> {
    /// 往 `rack` 处盘架的第 `slot` 格插一块新盘。
    pub fn disk(&mut self, rack: [Coord; 3], slot: usize, key: &str) -> Result<()> {
        self.factory()?;
        let host = self.st.factory.as_mut().context("没开工厂包")?;
        host.stage_disk(rack, slot, key)
    }

    /// 拿着 `held` 右键 `pos` 处的库网接口（方块名 `name`），定它看哪种物品。
    pub fn port(&mut self, pos: [Coord; 3], name: &str, held: &str) -> Result<()> {
        self.factory()?;
        let host = self.st.factory.as_mut().context("没开工厂包")?;
        host.stage_port(pos, name, held)
    }

    /// 从终端 `term` 存入 `count` 个物品。
    pub fn vault_put(&mut self, term: [Coord; 3], item: &str, count: u32) -> Result<()> {
        self.factory()?;
        let host = self.st.factory.as_mut().context("没开工厂包")?;
        host.stage_vault_put(term, item, count)
    }
}
