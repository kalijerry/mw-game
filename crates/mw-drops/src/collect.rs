//! 掉落物的拾取与吸附逻辑：拆分为纯拾取与可门控吸附，避免满背包时物品被反复拉起悬停。

use crate::drops::Drops;
use crate::loc::DropLocation;

impl Drops {
    /// 玩家身体中心在普通世界 `player`：拾取与吸附普通世界掉落物。
    ///
    /// 本方法对吸附区间不做容量预判；若需在背包放不下时停止吸附，请改用
    /// [`Drops::pickup_in`] 配合带容量检查的 [`Drops::attract_in`]。
    pub fn collect(
        &mut self,
        player: [f64; 3],
        dt: f32,
        accept: &mut dyn FnMut(u32, u32) -> u32,
    ) -> Vec<(u32, u32)> {
        self.collect_in(&DropLocation::overworld(), player, dt, accept)
    }

    /// 玩家身体中心在 `loc` 空间的 `player`：拾取并无条件吸附同一空间内的掉落物。
    ///
    /// 若需在背包放不下时停止吸附，请改用 [`Drops::pickup_in`] 配合带容量检查的 [`Drops::attract_in`]。
    pub fn collect_in(
        &mut self,
        loc: &DropLocation,
        player: [f64; 3],
        dt: f32,
        accept: &mut dyn FnMut(u32, u32) -> u32,
    ) -> Vec<(u32, u32)> {
        let got = self.pickup_in(loc, player, accept);
        self.attract_in(loc, player, dt, &|_, _, _| true);
        got
    }

    /// 仅拾取 `loc` 空间内冷却已过且位于拾取半径内的掉落物，不改动其他掉落物的位置或速度。
    pub fn pickup_in(
        &mut self,
        loc: &DropLocation,
        player: [f64; 3],
        accept: &mut dyn FnMut(u32, u32) -> u32,
    ) -> Vec<(u32, u32)> {
        let p = self.params;
        let locs = &self.locs;
        let mut got = Vec::new();
        self.list.retain_mut(|d| {
            let matches = match locs.get(&d.id) {
                Some(l) => l.same_space(loc),
                None => loc.is_overworld(),
            };
            if !matches || d.delay > 0.0 {
                return true;
            }
            let dist = distance(player, d.pos);
            if dist > f64::from(p.pickup_radius) {
                return true;
            }
            let left = accept(d.item, d.count);
            if left < d.count {
                got.push((d.item, d.count - left));
            }
            d.count = left;
            left > 0
        });
        self.prune();
        got
    }

    /// 仅吸附 `loc` 空间内冷却已过、处于 `(pickup_radius, attract_radius]` 且满足 `can_accept` 的掉落物。
    ///
    /// `can_accept(item, data, count)` 返回 `false` 时完全保持掉落物位置与速度不变，
    /// 防止背包放不下时被拉起悬停抖动。
    pub fn attract_in(
        &mut self,
        loc: &DropLocation,
        player: [f64; 3],
        dt: f32,
        can_accept: &dyn Fn(u32, u32, u32) -> bool,
    ) {
        let radius = self.params.attract_radius;
        self.attract_in_radius(loc, player, dt, radius, can_accept);
    }

    /// 同 [`Drops::attract_in`]，但允许由宿主按 `magnet_pull` 等效果指定更大的吸附半径。
    pub fn attract_in_radius(
        &mut self,
        loc: &DropLocation,
        player: [f64; 3],
        dt: f32,
        radius: f32,
        can_accept: &dyn Fn(u32, u32, u32) -> bool,
    ) {
        let p = self.params;
        let locs = &self.locs;
        let data = &self.data;
        let max_radius = f64::from(radius.max(p.attract_radius));
        for d in &mut self.list {
            let matches = match locs.get(&d.id) {
                Some(l) => l.same_space(loc),
                None => loc.is_overworld(),
            };
            if !matches || d.delay > 0.0 {
                continue;
            }
            let to = [
                player[0] - d.pos[0],
                player[1] - d.pos[1],
                player[2] - d.pos[2],
            ];
            let dist = (to[0] * to[0] + to[1] * to[1] + to[2] * to[2]).sqrt();
            if dist <= f64::from(p.pickup_radius) || dist > max_radius {
                continue;
            }
            let drop_data = data.get(&d.id).copied().unwrap_or(0);
            if !can_accept(d.item, drop_data, d.count) {
                continue;
            }
            let pull = (f64::from(p.attract_speed * dt) / dist).min(1.0);
            for (k, t) in to.iter().enumerate() {
                d.pos[k] += t * pull;
                d.vel[k] = 0.0;
            }
        }
    }
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}
