//! 游戏宿主之间共享的掉落状态。旧版存档仍按原物品表和字节格式读取。
use mw_drops::{DropEnv, DropLocation, Drops, Field, ItemDrop};
use mw_runtime::Coord;
use std::collections::BTreeSet;

use crate::DropsSystem;

impl DropsSystem {
    /// 不复制物品堆的渲染视图。
    pub fn iter(&self) -> impl Iterator<Item = &ItemDrop> {
        self.drops.iter()
    }
    /// 在指定位置散落，按物品上限拆分，冷却单位为秒。
    pub fn scatter(&mut self, pos: [f64; 3], item: u32, count: u32, max: u32, delay: f32) {
        self.total_spawned = self.total_spawned.saturating_add(u64::from(count));
        self.drops.scatter(pos, item, count, max, delay);
    }
    /// 按给定初速投出一堆物品，冷却单位为秒。
    pub fn spawn(&mut self, pos: [f64; 3], vel: [f32; 3], item: u32, count: u32, delay: f32) {
        self.total_spawned = self.total_spawned.saturating_add(u64::from(count));
        self.drops.spawn(pos, vel, item, count, delay);
    }
    /// 在指定空间/参考系内散落，按物品上限拆分，冷却单位为秒。
    pub fn scatter_in(
        &mut self,
        loc: DropLocation,
        pos: [f64; 3],
        item: u32,
        count: u32,
        max: u32,
        delay: f32,
    ) {
        self.total_spawned = self.total_spawned.saturating_add(u64::from(count));
        self.drops
            .scatter_with_in(loc, pos, item, 0, count, max, delay);
    }
    /// 在指定空间/参考系内按给定初速投出一堆物品，冷却单位为秒。
    pub fn spawn_in(
        &mut self,
        loc: DropLocation,
        pos: [f64; 3],
        vel: [f32; 3],
        item: u32,
        count: u32,
        delay: f32,
    ) -> Option<u64> {
        let id = self
            .drops
            .spawn_with_in(loc, pos, vel, item, 0, count, delay)?;
        self.total_spawned = self.total_spawned.saturating_add(u64::from(count));
        Some(id)
    }
    /// 推进一个物理步，按地形、水流和堆叠上限合并或移除物品。
    pub fn step(&mut self, dt: f32, ground: &dyn Field, limit: &dyn Fn(u32) -> u32) {
        self.drops.tick(dt, ground, limit);
    }
    /// 以显式物理环境推进全部掉落物一个物理步。
    #[allow(dead_code)]
    pub(crate) fn step_with_env(
        &mut self,
        dt: f32,
        env: &DropEnv,
        ground: &dyn Field,
        limit: &dyn Fn(u32) -> u32,
    ) {
        self.drops.tick_with_env(dt, env, ground, limit);
    }
    /// 仅以指定空间/参考系的环境和地形推进该空间内的掉落物。
    pub fn step_in(
        &mut self,
        loc: &DropLocation,
        dt: f32,
        env: &DropEnv,
        ground: &dyn Field,
        limit: &dyn Fn(u32) -> u32,
    ) {
        self.drops.tick_in(loc, dt, env, ground, limit);
    }
    /// 仅推进指定空间且所在区块满足 `active` 的掉落物；范围外保持可见、不老化、不积分且不合并。
    pub fn step_in_chunks(
        &mut self,
        loc: &DropLocation,
        dt: f32,
        env: &DropEnv,
        ground: &dyn Field,
        limit: &dyn Fn(u32) -> u32,
        active: &dyn Fn([Coord; 3]) -> bool,
    ) {
        self.drops
            .tick_in_chunks(loc, dt, env, ground, limit, active);
    }
    /// 查询掉落物所属的维度、附着空间与参考系。
    pub fn location_of(&self, id: u64) -> DropLocation {
        self.drops.location_of(id)
    }
    /// 更新指定掉落物所属空间与参考系（进出空间交接使用）。
    #[allow(dead_code)]
    pub(crate) fn set_location(&mut self, id: u64, loc: DropLocation) {
        self.drops.set_location(id, loc);
    }
    /// 原子切换掉落物的空间归属、位置与速度，保留稳定编号、数据号、年龄与冷却。
    pub fn transfer_to(
        &mut self,
        id: u64,
        loc: DropLocation,
        pos: [f64; 3],
        vel: [f32; 3],
    ) -> bool {
        self.drops.transfer_to(id, loc, pos, vel)
    }
    /// 判断指定掉落物是否位于普通世界默认空间。
    pub fn is_overworld(&self, id: u64) -> bool {
        self.drops.is_overworld(id)
    }
    /// 判断指定掉落物是否位于给定空间/参考系。
    pub fn is_in(&self, id: u64, loc: &DropLocation) -> bool {
        self.drops.is_in(id, loc)
    }
    /// 是否存在任何位于非普通世界空间内的掉落物。
    pub(crate) fn has_non_overworld_locs(&self) -> bool {
        self.drops.iter().any(|d| !self.drops.is_overworld(d.id))
    }
    /// 按玩家中心拾取普通世界掉落物。回调返回未收下的件数，结果仅含实际取走的数量。
    pub fn collect(
        &mut self,
        body: [f64; 3],
        dt: f32,
        accept: &mut dyn FnMut(u32, u32) -> u32,
    ) -> Vec<(u32, u32)> {
        let taken = self.drops.collect(body, dt, accept);
        self.total_picked = self
            .total_picked
            .saturating_add(taken.iter().map(|(_, n)| u64::from(*n)).sum());
        taken
    }
    /// 按玩家中心拾取指定空间/参考系内的掉落物（严格隔离其他空间）。
    pub fn collect_in(
        &mut self,
        loc: &DropLocation,
        body: [f64; 3],
        dt: f32,
        accept: &mut dyn FnMut(u32, u32) -> u32,
    ) -> Vec<(u32, u32)> {
        let taken = self.drops.collect_in(loc, body, dt, accept);
        self.total_picked = self
            .total_picked
            .saturating_add(taken.iter().map(|(_, n)| u64::from(*n)).sum());
        taken
    }
    /// 仅拾取指定空间/参考系内冷却已过且在拾取半径内的掉落物，不触发吸附。
    pub fn pickup_in(
        &mut self,
        loc: &DropLocation,
        body: [f64; 3],
        accept: &mut dyn FnMut(u32, u32) -> u32,
    ) -> Vec<(u32, u32)> {
        let taken = self.drops.pickup_in(loc, body, accept);
        self.total_picked = self
            .total_picked
            .saturating_add(taken.iter().map(|(_, n)| u64::from(*n)).sum());
        taken
    }
    /// 仅吸附指定空间/参考系内冷却已过、处于吸附区间且满足 `can_accept(item, data, count)` 的掉落物。
    pub fn attract_in(
        &mut self,
        loc: &DropLocation,
        body: [f64; 3],
        dt: f32,
        can_accept: &dyn Fn(u32, u32, u32) -> bool,
    ) {
        self.drops.attract_in(loc, body, dt, can_accept);
    }
    /// 同 [`Self::attract_in`]，允许按 `magnet_pull` 等效果传入更大的吸附半径。
    pub fn attract_in_radius(
        &mut self,
        loc: &DropLocation,
        body: [f64; 3],
        dt: f32,
        radius: f32,
        can_accept: &dyn Fn(u32, u32, u32) -> bool,
    ) {
        self.drops
            .attract_in_radius(loc, body, dt, radius, can_accept);
    }
    /// 原有单机存档的物品表顺序由宿主固定。旧档另由宿主提供同一编号映射。
    pub fn legacy_bytes(&self) -> Vec<u8> {
        self.drops.to_bytes()
    }
    /// 校验旧域中的浮点值、计数、编号和容量，失败不替换现有物品堆。
    pub fn load_legacy(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut drops = Drops::new();
        let cap = drops.params.cap;
        // 规则库前缀为版本、条数、下一编号，后面每堆定长。
        if bytes.len() > 16 + cap * mw_drops::RECORD_BYTES {
            return Err("掉落数量超限".into());
        }
        drops.restore(bytes).map_err(|e| e.to_string())?;
        let next = u64::from_le_bytes(bytes[8..16].try_into().map_err(|_| "缺少下一编号")?);
        let mut seen = BTreeSet::new();
        if next > u64::MAX - u64::from(u32::MAX)
            || drops.iter().any(|d| {
                d.count == 0
                    || d.id >= next
                    || !seen.insert(d.id)
                    || !d.age.is_finite()
                    || d.age < 0.
                    || d.age >= drops.params.lifetime
                    || !d.delay.is_finite()
                    || d.delay < 0.
                    || d.pos.iter().any(|x| !x.is_finite())
                    || d.vel.iter().any(|x| !x.is_finite())
            })
        {
            return Err("掉落物存档字段非法".into());
        }
        self.drops = drops;
        self.total_spawned = self.item_sum();
        self.total_picked = 0;
        self.queued.clear();
        Ok(())
    }
}
