//! 布景里接管线和备料的几样：灌液、定流向、往柜子里放货。

use super::Scene;
use anyhow::{ensure, Context, Result};
use mw_coord::Coord;
use mw_items::ItemStack;
use mw_world::BlockPos;

impl Scene<'_> {
    /// 把 `from` 到 `to`（含）之间的区块都载入。大厂房里整块是空气的区块没人摆方块，
    /// 不载入的话结构检查会当成缺口。
    pub fn load(&mut self, from: [Coord; 3], to: [Coord; 3]) -> Result<()> {
        let [a, b] = [from, to].map(super::chunk_of);
        for x in a.x..=b.x {
            for y in a.y..=b.y {
                for z in a.z..=b.z {
                    self.st.ensure_resident(mw_world::ChunkPos::new(x, y, z))?;
                }
            }
        }
        Ok(())
    }

    /// 往 `pos` 处的储罐灌 `ml` 毫升；那里是机器时灌进第一个进液罐。
    pub fn pour(&mut self, pos: [Coord; 3], fluid: &str, ml: u32) -> Result<()> {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        let id = self.factory()?.industry.shop.fluid_id(fluid);
        let id = id.with_context(|| format!("没有流体 {fluid}"))?;
        let host = self.st.factory.as_mut().context("没开工厂包")?;
        let poured = match host.pour_tank(at, fluid, ml) {
            Some(poured) => poured,
            None => self
                .factory()?
                .industry
                .with_machine(at, |machine| {
                    let mut tank = machine.tanks_in[0].write().ok()?;
                    tank.fill(id, ml).ok()
                })
                .flatten(),
        };
        ensure!(poured == Some(ml), "{fluid} 没灌进去");
        Ok(())
    }

    /// `pos` 处的储罐里有多少毫升 `fluid`；那里没有储罐时报错。
    pub fn tank(&mut self, pos: [Coord; 3], fluid: &str) -> Result<u32> {
        self.factory()?;
        let host = self.st.factory.as_mut().context("没开工厂包")?;
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        host.tank_holds(at, fluid).context("这一格没有储罐")
    }

    /// 给管道格 `from` 定流向相邻的 `toward`。
    pub fn arrow(&mut self, from: [Coord; 3], toward: [Coord; 3]) -> Result<()> {
        self.arrows(&[(from, toward)])
    }

    /// 同 [`Self::arrow`]，一批只同步一次工厂线；成千上万条管线用它。
    pub fn arrows(&mut self, all: &[([Coord; 3], [Coord; 3])]) -> Result<()> {
        self.factory()?;
        let host = self.st.factory.as_mut().context("没开工厂包")?;
        for &(from, toward) in all {
            let [a, b] = [from, toward].map(|p| BlockPos::new(p[0], p[1], p[2]));
            ensure!(host.set_arrow(a, b), "管道 {from:?} 定不了方向");
        }
        Ok(())
    }

    /// 往 `pos` 处的容器里添 `count` 个物品，按容器自己的叠放规则装；装不下时报错。
    pub fn stock(&mut self, pos: [Coord; 3], item: &str, count: u32) -> Result<()> {
        self.land()?;
        let chests = &mut self.st.chests;
        let id = chests.items().id(item);
        let id = id.with_context(|| format!("没有物品 {item}"))?;
        let held = chests.containers.get(pos).context("这一格没有容器")?;
        let mut chest = held.clone();
        let got = chest.give(ItemStack::new(id, count));
        ensure!(got == count, "{item} 只放进 {got} 件");
        chests.containers.set_slots(pos, chest.slots().to_vec());
        chests.mark_external();
        Ok(())
    }

    /// `pos` 处容器里一共有多少件。
    pub fn total(&mut self, pos: [Coord; 3]) -> Result<u32> {
        self.land()?;
        let held = self.st.chests.containers.get(pos);
        let held = held.context("这一格没有容器")?;
        Ok(held.slots().iter().flatten().map(|s| s.count).sum())
    }
}
