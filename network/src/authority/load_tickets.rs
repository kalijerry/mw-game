//! 权威服务端的加载票宿主：统一出生区保护、指令票、内部临时票与持久化。
//!
//! 只按整数游戏毫秒清理过期票据，不读取墙钟；不改变决策 `0005-sandbox.md`
//! 规定的工厂推进方式（工厂仍独立于可见性推进）。

#[cfg_attr(not(test), allow(dead_code))]
pub(in crate::authority) mod loader;
pub(in crate::authority) mod portal;
#[cfg(test)]
mod portal_tests;

use anyhow::{anyhow, Result};
use mw_coord::{coord, Coord};
use mw_save::StateStore;
use mw_world::{
    ChunkPos, LoadTicket, LoadTickets, TicketBudget, TicketSource, DEFAULT_SPAWN_LOAD_RADIUS,
    DEFAULT_TICKET_VERTICAL_RADIUS, LOAD_TICKETS_DOMAIN,
};
use std::collections::BTreeSet;

/// 服务端单维度的加载票宿主。
#[derive(Clone, Debug)]
pub(in crate::authority) struct TicketHost {
    tickets: LoadTickets,
    /// 旧式授权文件（无世界 `spawn` 元数据）传入的单块出生保护集合；
    /// `spawn_radius == 0` 时为空，确保设 `0` 可完全关闭出生区强制加载。
    extra_spawn: BTreeSet<ChunkPos>,
    extra_rev: u64,
    spawn_radius: u8,
}

impl Default for TicketHost {
    fn default() -> Self {
        Self {
            tickets: LoadTickets::new(TicketBudget::default()),
            extra_spawn: BTreeSet::new(),
            extra_rev: 0,
            spawn_radius: DEFAULT_SPAWN_LOAD_RADIUS,
        }
    }
}

impl TicketHost {
    /// 从存档打开加载票集合；若存档无记录则按 `spawn` 与 `spawn_radius` 初始化出生区票。
    /// `spawn_radius == 0` 时关闭出生区强制加载并清空既有出生区票。
    pub(in crate::authority) fn open(
        store: &mut dyn StateStore,
        spawn: Option<[i64; 3]>,
        spawn_radius: u8,
        fallback_spawn: impl IntoIterator<Item = ChunkPos>,
    ) -> Result<Self> {
        let mut tickets = match store.read_state(LOAD_TICKETS_DOMAIN)? {
            Some(bytes) => {
                LoadTickets::decode(&bytes).map_err(|e| anyhow!("load_tickets 存档无效：{e}"))?
            }
            None => LoadTickets::new(TicketBudget::default()),
        };
        let mut extra_spawn = BTreeSet::new();
        if spawn_radius == 0 {
            let _ = tickets.remove_matching(|t| t.source == TicketSource::Spawn);
        } else if let Some([x, y, z]) = spawn {
            let center = ChunkPos::new(
                (x as Coord).div_euclid(coord(mw_world::CHUNK_SIZE)),
                (y as Coord).div_euclid(coord(mw_world::CHUNK_SIZE)),
                (z as Coord).div_euclid(coord(mw_world::CHUNK_SIZE)),
            );
            tickets
                .set_spawn(center, spawn_radius, DEFAULT_TICKET_VERTICAL_RADIUS)
                .map_err(|e| anyhow!("初始化出生区加载票失败：{e}"))?;
        } else {
            // 兼容没有世界 `spawn` 元数据的授权文件模式（如集成测试与静态名单服）。
            extra_spawn.extend(fallback_spawn);
        }
        Ok(Self {
            tickets,
            extra_spawn,
            extra_rev: 0,
            spawn_radius,
        })
    }

    /// 持久化当前加载票（含带到期时间的临时票）。
    pub(in crate::authority) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        store.write_state(LOAD_TICKETS_DOMAIN, &self.tickets.encode())?;
        Ok(())
    }

    /// 判断 `pos` 是否受加载票（含出生区票）保护，绝不被常驻池淘汰。
    pub(in crate::authority) fn is_protected(&self, pos: ChunkPos) -> bool {
        self.tickets.is_forced(pos) || self.extra_spawn.contains(&pos)
    }

    /// 当前出生区水平半径（`0` 表示关闭）。
    #[allow(dead_code)]
    pub(in crate::authority) fn spawn_radius(&self) -> u8 {
        self.spawn_radius
    }

    /// 调整出生区水平半径（`0` 关闭出生区强制加载并清空 `extra_spawn`）。
    #[cfg(test)]
    pub(in crate::authority) fn set_spawn_radius(
        &mut self,
        spawn: Option<[i64; 3]>,
        radius_h: u8,
    ) -> Result<Option<u64>> {
        self.spawn_radius = radius_h;
        if radius_h == 0 {
            if !self.extra_spawn.is_empty() {
                self.extra_spawn.clear();
                self.extra_rev = self.extra_rev.wrapping_add(1);
            }
            return Ok(self.tickets.set_spawn(
                ChunkPos::new(0, 0, 0),
                0,
                DEFAULT_TICKET_VERTICAL_RADIUS,
            )?);
        }
        let center = spawn.map_or(ChunkPos::new(0, 0, 0), |[x, y, z]| {
            mw_world::BlockPos::new(x as Coord, y as Coord, z as Coord).chunk()
        });
        Ok(self
            .tickets
            .set_spawn(center, radius_h, DEFAULT_TICKET_VERTICAL_RADIUS)?)
    }

    /// 登记单块兼容出生保护（测试与无 `spawn` 元数据场景使用）。
    #[cfg(test)]
    pub(in crate::authority) fn protect_spawn_chunk(&mut self, pos: ChunkPos) {
        if self.spawn_radius > 0 && self.extra_spawn.insert(pos) {
            self.extra_rev = self.extra_rev.wrapping_add(1);
        }
    }

    /// 按当前整数游戏毫秒清理过期票据，返回已失效的票据列表。
    pub(in crate::authority) fn expire(&mut self, now_ms: u64) -> Vec<LoadTicket> {
        self.tickets.expire(now_ms)
    }

    /// 新增加载票（指令或内部临时票接口）；超出预算时原子拒绝。
    #[allow(clippy::too_many_arguments)]
    pub(in crate::authority) fn add(
        &mut self,
        source: TicketSource,
        owner: u64,
        center: ChunkPos,
        radius_h: u8,
        radius_v: u8,
        expires_at_ms: Option<u64>,
        now_ms: u64,
    ) -> Result<LoadTicket> {
        Ok(self.tickets.add(
            source,
            owner,
            center,
            radius_h,
            radius_v,
            expires_at_ms,
            now_ms,
        )?)
    }

    /// 续期既有加载票（`None` 转为永久票）。
    pub(in crate::authority) fn renew(
        &mut self,
        id: u64,
        expires_at_ms: Option<u64>,
    ) -> Result<LoadTicket> {
        Ok(self.tickets.renew(id, expires_at_ms)?)
    }

    /// 供同模块扩展访问内部票据集合（所有配额校验均在 `LoadTickets` 内执行）。
    pub(in crate::authority) fn tickets_ref(&self) -> &LoadTickets {
        &self.tickets
    }

    /// 按编号查询单条加载票。
    pub(in crate::authority) fn get(&self, id: u64) -> Option<LoadTicket> {
        self.tickets.get(id)
    }

    /// 按编号移除加载票。
    pub(in crate::authority) fn remove(&mut self, id: u64) -> Option<LoadTicket> {
        self.tickets.remove(id)
    }

    /// 移除指定中心区块的指令加载票。
    pub(in crate::authority) fn remove_command_at(&mut self, center: ChunkPos) -> Vec<LoadTicket> {
        self.tickets
            .remove_matching(|t| t.source == TicketSource::Command && t.center == center)
    }

    /// 移除所有指令加载票。
    pub(in crate::authority) fn remove_all_command(&mut self) -> Vec<LoadTicket> {
        self.tickets
            .remove_matching(|t| t.source == TicketSource::Command)
    }

    /// 按编号升序返回所有加载票。
    pub(in crate::authority) fn list(&self) -> Vec<LoadTicket> {
        self.tickets.list()
    }

    /// 查询覆盖 `pos` 的所有加载票（含兼容出生块时以伪提示返回）。
    pub(in crate::authority) fn query(&self, pos: ChunkPos) -> (Vec<LoadTicket>, bool) {
        (
            self.tickets.tickets_covering(pos),
            self.extra_spawn.contains(&pos),
        )
    }

    /// 当前去重强制区块总数（供 `resident_limit` 与回显使用）。
    pub(in crate::authority) fn world_chunk_count(&self) -> usize {
        if self.extra_spawn.is_empty() {
            return self.tickets.world_chunk_count();
        }
        let mut count = self.tickets.world_chunk_count();
        for p in &self.extra_spawn {
            if !self.tickets.is_forced(*p) {
                count += 1;
            }
        }
        count
    }

    /// 当前世界预算上限。
    pub(in crate::authority) fn world_limit(&self) -> usize {
        self.tickets.budget().world_limit
    }

    /// 修订号（供命令回执使用）。
    pub(in crate::authority) fn rev(&self) -> u64 {
        self.tickets.rev()
    }

    /// 完整保护状态修订号（含兼容出生块集合），供驻留对账跳过重复全扫。
    pub(in crate::authority) fn state_rev(&self) -> (u64, u64) {
        (self.tickets.rev(), self.extra_rev)
    }

    /// 当前受票据覆盖的所有区块（仅 `LoadTickets` 内的票据）。
    pub(in crate::authority) fn forced_chunks(&self) -> &BTreeSet<ChunkPos> {
        self.tickets.forced_chunks()
    }

    /// 是否没有任何加载票或兼容出生保护区块。
    pub(in crate::authority) fn is_empty(&self) -> bool {
        self.tickets.is_empty() && self.extra_spawn.is_empty()
    }
}

impl super::state::AuthorityState {
    /// 每个模拟刻按世界整数游戏毫秒清理过期临时票据，并同步有效模拟集合与驻留/停放状态。
    pub(in crate::authority) fn tick_load_tickets(&mut self) {
        let now = self.world.now_ms();
        let expired = !self.load_tickets.expire(now).is_empty();
        self.sync_forced_sim_chunks();
        if expired {
            self.reconcile_residency();
        }
    }

    /// 开服/恢复时清理过期票据并同步 `forced_sim_chunks`；区域模式同时重新挂载强制区块。
    pub(in crate::authority) fn resume_ticket_chunks(&mut self) -> Result<()> {
        let now = self.world.now_ms();
        let _ = self.load_tickets.expire(now);
        self.sync_forced_sim_chunks();
        if !self.has_chunk_loader() {
            return Ok(());
        }
        let list: Vec<ChunkPos> = self.load_tickets.forced_chunks().iter().copied().collect();
        if list.is_empty() {
            return Ok(());
        }
        let loaded = self.ensure_resident_many(&list)?;
        if loaded < list.len() {
            eprintln!("mw-network: 恢复加载票区块仅挂载 {loaded}/{}", list.len());
        }
        Ok(())
    }
}
