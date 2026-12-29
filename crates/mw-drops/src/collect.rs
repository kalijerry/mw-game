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
        let max_r = f64::from(radius.max(p.attract_radius));
        self.pull_in(loc, player, max_r, can_accept, |d, to, dist| {
            let pull = (f64::from(p.attract_speed * dt) / dist).min(1.0);
            for (k, t) in to.iter().enumerate() {
                d.pos[k] += t * pull;
                d.vel[k] = 0.0;
            }
        });
    }

    /// 以速度牵引方式吸附 `loc` 空间内冷却已过、处于 `(pickup_radius, attract_radius]`
    /// 且满足 `can_accept(item, data, count)` 的掉落物。
    ///
    /// 按距离近强远弱加速牵引并自动唤醒休眠态；满包时保持位置、速度与休眠态不变（#3232）。
    pub fn attract_vel_in(
        &mut self,
        loc: &DropLocation,
        player: [f64; 3],
        dt: f32,
        can_accept: &dyn Fn(u32, u32, u32) -> bool,
    ) {
        self.attract_vel_in_radius(loc, player, dt, self.params.attract_radius, can_accept);
    }

    /// 同 [`Drops::attract_vel_in`]，允许指定更大的吸附半径。
    pub fn attract_vel_in_radius(
        &mut self,
        loc: &DropLocation,
        player: [f64; 3],
        dt: f32,
        radius: f32,
        can_accept: &dyn Fn(u32, u32, u32) -> bool,
    ) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let p = self.params;
        let max_r = f64::from(radius.max(p.attract_radius));
        let mut wake_ids = Vec::new();
        self.pull_in(loc, player, max_r, can_accept, |d, to, dist| {
            let prox = (1.0 - dist / max_r).clamp(0.0, 1.0);
            let speed = f64::from(p.attract_speed) * (0.35 + 0.65 * prox);
            let blend = 1.0 - (-(8.0 + 18.0 * prox) * f64::from(dt)).exp();
            for (k, t) in to.iter().enumerate() {
                let cur = f64::from(d.vel[k]);
                d.vel[k] = (cur + ((t / dist) * speed - cur) * blend) as f32;
            }
            wake_ids.push(d.id);
        });
        for id in wake_ids {
            self.wake_drop(id);
        }
    }

    fn pull_in(
        &mut self,
        loc: &DropLocation,
        player: [f64; 3],
        max_r: f64,
        can_accept: &dyn Fn(u32, u32, u32) -> bool,
        mut apply: impl FnMut(&mut crate::ItemDrop, [f64; 3], f64),
    ) {
        let min_r = f64::from(self.params.pickup_radius);
        for d in &mut self.list {
            let same = self
                .locs
                .get(&d.id)
                .map_or_else(|| loc.is_overworld(), |l| l.same_space(loc));
            if !same || d.delay > 0.0 {
                continue;
            }
            let to = [0, 1, 2].map(|k| player[k] - d.pos[k]);
            let dist = (to[0] * to[0] + to[1] * to[1] + to[2] * to[2]).sqrt();
            if !dist.is_finite() || dist <= min_r || dist > max_r {
                continue;
            }
            let data = self.data.get(&d.id).copied().unwrap_or(0);
            if can_accept(d.item, data, d.count) {
                apply(d, to, dist);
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
