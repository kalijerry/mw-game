//! 额外静态灯在三个世界轴上的区间位集。相交后得到像素附近的原灯表槽位。
use super::{Entry, MORE};
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use mw_trace::Site;

#[cfg(test)]
mod tests;

const EDGE: f32 = 8.;
const SIDE: usize = 16;
const MIN_ACTIVE: usize = 8;
// 轴上坐标用渲染原点下的浮点数；限制计算区间，给距离运算留足精度。
const SAFE_COORD: f32 = 65_536.;
const PAD: f32 = 1. / 16.;
const _: () = assert!(MORE < 64); // 着色器用两个满字标记顺序扫描

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Table {
    start: [f32; 4], // w 为有效灯数，0 表示走原循环
    axes: [[u32; 4]; 3 * SIDE / 2],
}

pub(super) fn active(lamps: &[Entry; MORE]) -> usize {
    lamps.iter().take_while(|lamp| lamp.color[3] > 0.).count()
}

impl Table {
    pub(super) fn build(eye: Vec3, lamps: &[Entry]) -> Self {
        mw_trace::zone!("draw.scene.static-lamps.build", lamps.len());
        let mut table = Self::zeroed();
        let half = EDGE * (SIDE / 2) as f32;
        if lamps.len() < MIN_ACTIVE
            || !eye.is_finite()
            || eye.abs().max_element() > SAFE_COORD - half - EDGE
        {
            return table;
        }
        let start = (eye / EDGE).floor() * EDGE - Vec3::splat(half);
        for (slot, lamp) in lamps.iter().enumerate() {
            let at = Vec3::from_slice(&lamp.at);
            let range = lamp.at[3];
            if !at.is_finite()
                || at.abs().max_element() > SAFE_COORD
                || !range.is_finite()
                || range < 0.
            {
                return Self::zeroed();
            }
            // 方块光非负。bounce_of 只在修正后的 L1 距离小于 range + 6 时着色。
            // hue 为零的灯只能更新无色的 nearest，不能挡住或等于随后能着色的灯。
            // lamp_known 的 L1 半径更小。灯板只在原中心的欧氏距离小于 range + 1
            // 时调整光心；此时每个轴也必在半径内。留 PAD 吸收着色器里的舍入误差。
            let radius = range + 6. + PAD;
            let centre = at - start;
            for axis in 0..3 {
                let lo = ((centre[axis] - radius) / EDGE).floor();
                let hi = ((centre[axis] + radius) / EDGE).floor();
                if hi < 0. || lo >= SIDE as f32 {
                    continue;
                }
                let word = slot / 32;
                let bit = 1 << (slot % 32);
                for bin in (lo.max(0.) as usize)..=(hi.min((SIDE - 1) as f32) as usize) {
                    table.axes[axis * (SIDE / 2) + bin / 2][2 * (bin % 2) + word] |= bit;
                }
            }
        }
        table.start = start.extend(lamps.len() as f32).to_array();
        table
    }

    fn axis(&self, axis: usize, bin: usize) -> u64 {
        let cell = self.axes[axis * (SIDE / 2) + bin / 2];
        let pair = 2 * (bin % 2);
        u64::from(cell[pair]) | (u64::from(cell[pair + 1]) << 32)
    }

    fn candidate_stats(&self, active: usize) -> (f64, usize) {
        if self.start[3] == 0. {
            return (active as f64, 0);
        }
        let mut sum = 0;
        let mut dense = 0;
        for z in 0..SIDE {
            let mask_z = self.axis(2, z);
            for y in 0..SIDE {
                let mask_yz = mask_z & self.axis(1, y);
                for x in 0..SIDE {
                    let count = (mask_yz & self.axis(0, x)).count_ones() as usize;
                    // 和着色器一样，剪不掉四盏以上时使用原循环。
                    if count + 4 >= active {
                        dense += 1;
                        sum += active;
                    } else {
                        sum += count;
                    }
                }
            }
        }
        (sum as f64 / (SIDE * SIDE * SIDE) as f64, dense)
    }
}

pub(super) fn record(table: &Table, active: usize) {
    if !mw_trace::recording() {
        return;
    }
    mw_trace::zone!("draw.scene.static-lamps.stats");
    static ACTIVE: Site = Site::new("static-lamps.active", file!(), line!());
    static CANDIDATES: Site = Site::new("static-lamps.candidates-per-cell", file!(), line!());
    static DENSE: Site = Site::new("static-lamps.dense-cells", file!(), line!());
    static ENABLED: Site = Site::new("static-lamps.bins-enabled", file!(), line!());
    let (mean, dense) = table.candidate_stats(active);
    mw_trace::plot(&ACTIVE, active as f64);
    // 对等体积的格子取平均。像素分布和超界像素占比需另测。
    mw_trace::plot(&CANDIDATES, mean);
    mw_trace::plot(&DENSE, dense as f64);
    mw_trace::plot(&ENABLED, f64::from(table.start[3] > 0.));
}
