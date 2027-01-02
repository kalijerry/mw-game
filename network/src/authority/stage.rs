//! 进程内布景：开发工具和功能试玩直接在权威世界里摆方块、装东西、走拍（#3350）。
//!
//! 边界：只有持有 [`AuthorityService`] 的本进程代码能调到，没有对应的网络请求码，
//! 联机玩家没有入口。落地走宿主成批写入、容器差量和逐拍推进这几条生产路径，
//! 只跳过距离、权限和背包消耗。

mod craft;
mod enemy_ships;
mod ring;
mod states;

use super::service::AuthorityService;
use super::state::{refresh_publications, AuthorityState, SimRequest};
use super::terrain::bulk::group;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, ensure, Context, Result};
use mw_coord::{coord, Coord};
use mw_items::ItemStack;
use mw_mod_containers::{ContainersStage, Write};
use mw_world::spectacle::Spectacle;
use mw_world::{BlockId, BlockPos, ChunkPos, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc;

mod plumbing;
mod vault;

pub use mw_factory_host::FactoryState;

/// 一批最多落地的方块数。
const LAND_BATCH: usize = 100_000;

pub(super) type Job = Box<dyn FnOnce(&mut AuthorityState) + Send>;

/// 一次布景里可做的事。摆下的方块先攒着，读世界、装东西、走拍前一起落地。
pub struct Scene<'a> {
    st: &'a mut AuthorityState,
    pending: BTreeMap<[Coord; 3], BlockId>,
}

impl Scene<'_> {
    /// 在 `pos` 摆方块。`name` 是存档里的方块名，可带朝向后缀，省略命名空间时按底座算。
    pub fn put(&mut self, pos: [Coord; 3], name: &str) -> Result<()> {
        let id = self.named(name)?;
        self.pending.insert(pos, id);
        Ok(())
    }

    fn named(&self, name: &str) -> Result<BlockId> {
        let full = format!("base:{name}");
        let id = [name, full.as_str()]
            .into_iter()
            .find_map(|n| self.st.catalog.block_names.iter().position(|b| b == n))
            .with_context(|| format!("没有方块 {name}"))?;
        Ok(BlockId(id as u32))
    }

    /// `pos` 上现在是什么方块，名字和 [`Self::put`] 收的一样。那里还没载入时为 `None`。
    pub fn block(&mut self, pos: [Coord; 3]) -> Result<Option<String>> {
        self.land()?;
        let snap = self.st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID);
        let (_, terrain) = snap.context("missing terrain snapshot")?;
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        let id = terrain.chunks.get(&at.chunk()).map(|c| c.get(at.local()));
        Ok(id.and_then(|b| self.st.catalog.block_names.get(b.0 as usize).cloned()))
    }

    /// 把摆下的方块落进世界。
    pub fn land(&mut self) -> Result<()> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let sets: Vec<_> = std::mem::take(&mut self.pending).into_iter().collect();
        let chunks: BTreeSet<ChunkPos> = sets.iter().map(|(p, _)| chunk_of(*p)).collect();
        for &pos in &chunks {
            self.st.ensure_resident(pos)?;
        }
        // 换成别的方块的箱子连内容一起没了，不留给后来的方块。
        let (_, terrain) = (self.st.world)
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?;
        let mut gone = ContainersStage::default();
        for &(p, id) in &sets {
            let at = BlockPos::new(p[0], p[1], p[2]);
            let old = terrain.chunks.get(&at.chunk()).map(|c| c.get(at.local()));
            if old != Some(id) && self.st.chests.containers.get(p).is_some() {
                gone.put(p, Write::Remove);
            }
        }
        self.st.dim.chests.commit(gone, self.st.dim.world.now_ms());
        // 整座厂区一次写进日志会超过单条记录上限，分批落。
        for batch in sets.chunks(LAND_BATCH) {
            ensure!(self.st.land_bulk(&group(batch))?, "布景写入被世界拒收");
        }
        let mut boxes = ContainersStage::default();
        self.st
            .chests
            .create_placed(&self.st.catalog.block_table, &sets, &mut boxes)?;
        self.st.dim.chests.commit(boxes, self.st.dim.world.now_ms());
        refresh_publications(self.st)?;
        // 工厂线马上认下新摆的机器和空箱子，之后装进箱子的东西才算“箱子变了”。
        self.st.sync_factory()?;
        Ok(())
    }

    /// 往 `pos` 处的容器第 `slot` 格放 `count` 个物品，原有内容被换掉。
    pub fn fill(&mut self, pos: [Coord; 3], slot: usize, item: &str, count: u32) -> Result<()> {
        self.land()?;
        let chests = &mut self.st.chests;
        let id = chests
            .items()
            .id(item)
            .with_context(|| format!("没有物品 {item}"))?;
        let held = chests.containers.get(pos).context("这一格没有容器")?;
        let mut slots = held.slots().to_vec();
        *slots.get_mut(slot).context("容器没有这一格")? = Some(ItemStack::new(id, count));
        chests.containers.set_slots(pos, slots);
        chests.mark_external();
        Ok(())
    }

    /// `pos` 处容器里某种物品的件数。
    pub fn count(&mut self, pos: [Coord; 3], item: &str) -> Result<u32> {
        self.land()?;
        let chests = &self.st.chests;
        let id = chests.items().id(item);
        let held = chests.containers.get(pos).context("这一格没有容器")?;
        Ok(held
            .slots()
            .iter()
            .flatten()
            .filter(|s| Some(s.item) == id)
            .map(|s| s.count)
            .sum())
    }

    /// 给 `pos` 处的机器或站点交料，和玩家在窗口里放料走同一处。
    pub fn feed(&mut self, pos: [Coord; 3], item: &str, count: u32) -> Result<()> {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        let got = self.factory()?.hand_in(at, item, count);
        ensure!(got == Ok(count), "{item} 没交进去：{got:?}");
        Ok(())
    }

    /// 给 `pos` 处的发电机加燃料。
    pub fn fuel(&mut self, pos: [Coord; 3], item: &str, count: u32) -> Result<()> {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        let got = self.factory()?.industry.add_fuel(at, item, count);
        ensure!(got > 0, "{item} 加不进去");
        Ok(())
    }

    /// 以房主的名义点着 `pos` 处的炸药，`fuse_ms` 毫秒后起爆。
    pub fn ignite(&mut self, pos: [Coord; 3], fuse_ms: u64) -> Result<()> {
        self.land()?;
        let (player, _) = self.st.grants.host().context("没有房主")?;
        let lit = self.st.ignite_charges(player, &[pos], fuse_ms)?;
        ensure!(lit > 0, "{pos:?} 不是能点着的炸药");
        Ok(())
    }

    /// 按下 `pos` 处页面上键为 `key` 的按钮。
    pub fn press(&mut self, pos: [Coord; 3], key: &str) -> Result<()> {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        let done = self.factory()?.press_site(at, key);
        done.map_err(anyhow::Error::msg)
    }

    /// 向 `pos` 处的站点发一条命令，和界面上的操作走同一处。
    pub fn command(&mut self, target: &str, op: &str, pos: [Coord; 3], args: &str) -> Result<()> {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        let sites = self.factory()?.sites.as_mut().context("没有装配站点")?;
        sites
            .command(target, op, at, args)
            .map_err(anyhow::Error::msg)?;
        Ok(())
    }

    /// 在 `pos_mm`（毫米）放一只常驻生物。
    pub fn summon(&mut self, kind: &str, pos_mm: [Coord; 3]) -> Result<()> {
        self.land()?;
        let stays = Some(mw_runtime::Residency::Persistent);
        let id = self.st.wildlife.summon(kind, pos_mm, stays);
        id.with_context(|| format!("放不出 {kind}"))?;
        Ok(())
    }

    /// 工厂线状态（机器、电网、储罐、结构），已和刚摆的方块对齐。
    pub fn factory(&mut self) -> Result<&mut FactoryState> {
        self.land()?;
        self.st.sync_factory()?;
        let host = self
            .st
            .factory
            .as_mut()
            .ok_or_else(|| anyhow!("没开工厂包"))?;
        Ok(host.state_mut())
    }

    /// 要下发给客户端的景象（监控画面、光束等）。
    pub fn spectacles(&mut self) -> Result<Vec<Spectacle>> {
        self.factory()?;
        let host = self.st.factory.as_ref().context("没开工厂包")?;
        Ok(host.spectacles().into_iter().map(|(_, s)| s).collect())
    }

    /// 记下当前维度在 `at` 建好了一座双塔天桥：随存档保存并下发给客户端画远景轮廓。
    pub fn found_sky_towers(&mut self, at: [Coord; 3]) -> Result<()> {
        self.land()?;
        self.st.decks.add_tower(BlockPos::new(at[0], at[1], at[2]));
        Ok(())
    }

    /// 世界走 `n` 拍。
    pub fn beats(&mut self, n: usize) -> Result<()> {
        self.land()?;
        for _ in 0..n {
            super::tick::tick(self.st)?;
        }
        Ok(())
    }
}

fn chunk_of(p: [Coord; 3]) -> ChunkPos {
    let [x, y, z] = p.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    ChunkPos::new(x, y, z)
}

impl AuthorityService {
    /// 在模拟线程上布景，做完返回 `work` 的结果。出错时已经落地的改动不回退，
    /// 调用方应丢弃这个世界。要留下结果再调 [`Self::save_at_boundary`]。
    pub fn stage<R: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Scene<'_>) -> Result<R> + Send + 'static,
    ) -> Result<R> {
        let (reply, rx) = mpsc::channel();
        let job: Job = Box::new(move |st| {
            st.server.srv_world.staging = true;
            let mut scene = Scene {
                st,
                pending: BTreeMap::new(),
            };
            let out = work(&mut scene).and_then(|r| scene.land().map(|()| r));
            scene.st.server.srv_world.staging = false;
            let _ = reply.send(out);
        });
        ensure!(
            self.queue.control(SimRequest::Stage(job)),
            "authority stopped"
        );
        rx.recv().context("authority stopped")?
    }

    #[cfg(test)]
    pub(in crate::authority) fn on_sim<R: Send + 'static>(
        &self,
        work: impl FnOnce(&mut AuthorityState) -> Result<R> + Send + 'static,
    ) -> Result<R> {
        let (reply, rx) = mpsc::channel();
        let job: Job = Box::new(move |st| {
            let _ = reply.send(work(st));
        });
        ensure!(
            self.queue.control(SimRequest::Stage(job)),
            "authority stopped"
        );
        rx.recv().context("authority stopped")?
    }
}
