//! 将投掷和拆除转换为物理输入。
use crate::DropsSystem;
use mw_drops::DropLocation;
use mw_runtime::Coord;

/// 刚落下的物品多久后才能被捡起（秒），避免挖开方块的瞬间就吸进背包。
const FRESH_DELAY: f32 = 0.4;
/// 玩家丢出的物品的冷却，丢出去不会立刻又被吸回来。
const THROWN_DELAY: f32 = 1.6;

impl DropsSystem {
    /// 地形、机器或方块拆除后，物品在原方块中心出现。
    pub fn broken(&mut self, at: [Coord; 3], item: u32, count: u32, max: u32) {
        self.scatter(at.map(|x| x as f64 + 0.5), item, count, max, FRESH_DELAY);
    }
    /// 同 [`Self::broken`]，保留附加数据号（`0` 为无数据，`DataId(n)` 对应 `n + 1`）。
    pub fn broken_with(&mut self, at: [Coord; 3], item: u32, data: u32, count: u32, max: u32) {
        self.total_spawned = self.total_spawned.saturating_add(u64::from(count));
        self.drops.scatter_with(
            at.map(|x| x as f64 + 0.5),
            item,
            data,
            count,
            max,
            FRESH_DELAY,
        );
    }
    /// 在指定附着空间内拆除方块后，物品留在原空间局部方块中心，不退回主世界。
    pub fn broken_in(
        &mut self,
        loc: DropLocation,
        at: [Coord; 3],
        item: u32,
        count: u32,
        max: u32,
    ) {
        self.scatter_in(
            loc,
            at.map(|x| x as f64 + 0.5),
            item,
            count,
            max,
            FRESH_DELAY,
        );
    }
    /// 按眼睛与朝向投掷，延迟拾取以免立即回到背包。
    pub fn throw(&mut self, eye: [f64; 3], forward: [f32; 3], item: u32, n: u32) {
        let mut start = std::array::from_fn(|i| eye[i] + f64::from(forward[i]) * 0.4);
        start[1] -= 0.2;
        let vel = jitter_throw_vel(forward, self.drops.next_id());
        self.spawn(start, vel, item, n, THROWN_DELAY);
    }
}

/// 为连续投掷施加极小的确定性微偏角；序号 0 保持主瞄准方向以兼容单次旧回放字节比对。
fn jitter_throw_vel(forward: [f32; 3], seq: u64) -> [f32; 3] {
    let mut vel = forward.map(|v| v * 5.);
    vel[1] += 1.5;
    if seq == 0 {
        return vel;
    }
    let phase = (seq as f32) * 2.399_963;
    let side = phase.sin() * 0.22;
    let lift = (phase * 1.618_034).cos() * 0.14;
    let h_len = forward[0].hypot(forward[2]);
    let (rx, rz) = if h_len > 1e-4 {
        (-forward[2] / h_len, forward[0] / h_len)
    } else {
        (1.0, 0.0)
    };
    [vel[0] + rx * side, vel[1] + lift, vel[2] + rz * side]
}
