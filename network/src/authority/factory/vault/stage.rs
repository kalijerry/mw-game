//! 布景用的库网操作：插盘、设接口、往库里存货。调用前工厂镜像要已对齐。

use super::super::FactoryHost;
use anyhow::{anyhow, ensure, Context, Result};
use mw_coord::Coord;
use mw_vault_host::{disk_for, Medium};
use mw_world::BlockPos;

fn at(p: [Coord; 3]) -> BlockPos {
    BlockPos::new(p[0], p[1], p[2])
}

impl FactoryHost {
    /// 往 `rack` 处盘架的第 `slot` 格插一块新盘。
    pub(in crate::authority) fn stage_disk(
        &mut self,
        rack: [Coord; 3],
        slot: usize,
        key: &str,
    ) -> Result<()> {
        let v = self.vault.as_mut().context("没开库网包")?;
        let disk = disk_for(key).with_context(|| format!("没有这种盘 {key}"))?;
        v.net
            .racks()
            .insert(at(rack), slot, disk)
            .map_err(|_| anyhow!("盘插不进去"))
    }

    /// 拿着 `held` 右键 `pos` 处的库网接口。
    pub(in crate::authority) fn stage_port(
        &mut self,
        pos: [Coord; 3],
        name: &str,
        held: &str,
    ) -> Result<()> {
        let v = self.vault.as_mut().context("没开库网包")?;
        let item = v
            .items
            .id(held)
            .with_context(|| format!("没有物品 {held}"))?;
        v.net.use_port(at(pos), name, Some(item));
        Ok(())
    }

    /// 从终端 `term` 存入 `count` 个物品，装不下算失败。
    pub(in crate::authority) fn stage_vault_put(
        &mut self,
        term: [Coord; 3],
        key: &str,
        count: u32,
    ) -> Result<()> {
        let v = self.vault.as_mut().context("没开库网包")?;
        let item = v.items.id(key).with_context(|| format!("没有物品 {key}"))?;
        let want = u64::from(count);
        let put = v.net.put(at(term), Medium::Item, item.0, want);
        ensure!(put == Some(Ok(want)), "{key} 没能存进盘里：{put:?}");
        Ok(())
    }
}
