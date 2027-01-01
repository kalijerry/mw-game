//! 水系观测只在调用时复制一片流域。普通区块取样不分配观测数组。
use super::{drainage, relief, Atlas, Coord};

/// 每格的定点单位数，大于 97 × 97 流网中最长无环路径。
pub(super) const HEAD: Coord = 16_384;

impl drainage::Node {
    pub(super) fn head(&self) -> Coord {
        self.spill * HEAD + Coord::from(self.grade)
    }
}

/// 海拔为绝对格高。沿 next 索引追踪水流，区域边缘的出口指向自身。
#[derive(Debug, Clone, Copy)]
pub struct FlowNode {
    /// 侵蚀后的原始地面。
    pub bed: Coord,
    /// 补水至出水口后的格高，最低为海面。
    pub spill: Coord,
    /// 同一流域数组内的下游节点索引。
    pub next: usize,
    /// 上游汇水量。
    pub rain: u32,
    /// 插值用的定点水头。每格 16384 个单位，保留平缓河谷的亚格坡降。
    pub head: i128,
}

/// 与实体取样同一路径的中间值，可检查河槽和湖岸。高度均为世界格。
#[derive(Debug, Clone, Copy)]
pub struct HydroProbe {
    /// 叠加细节但尚未切出河槽的高度，保留全局海床下限。
    pub raw_bed: Coord,
    /// 三角插值的真实地面。
    pub smooth_bed: Coord,
    /// 未经岸边衰减的局部噪声，单位为格。
    pub detail: Coord,
    /// 顶点抬升至溢流高度后，用相同重心权重插值得到的第二层高度。
    pub mask_bed: Coord,
    /// 有湖水时的实际水面。
    pub lake_level: Option<Coord>,
    /// 处于河道影响范围时的河心线高度。
    pub channel: Option<Coord>,
}

impl Atlas {
    /// 指定水系算法，不支持的版本不能回退。
    pub fn with_hydrology(mut self, version: u8) -> Result<Self, String> {
        self.water_v1 = match version {
            0 => false,
            1 => true,
            _ => return Err(format!("不支持的水系版本 {version}")),
        };
        Ok(self)
    }

    /// 返回指定位置所在大陆的 97 × 97 流网，按行存放，X 轴最快。
    pub fn drainage(&self, x: Coord, z: Coord) -> Vec<FlowNode> {
        let slot = self.region(self.locate(x, z).0);
        slot.get()
            .unwrap()
            .nodes
            .iter()
            .map(|n| FlowNode {
                bed: relief::absolute(self.sea, n.bed),
                spill: self.sea + n.spill,
                next: n.next,
                rain: n.rain,
                head: i128::from(self.sea) * i128::from(HEAD) + i128::from(n.head()),
            })
            .collect()
    }

    /// 按照存档选用的水系版本观察一列。
    pub fn probe(&self, x: Coord, z: Coord) -> HydroProbe {
        let (key, local) = self.locate(x, z);
        let slot = self.region(key);
        let plan = slot.get().unwrap();
        let r = self.recipes[plan.recipe];
        let floor = relief::ocean(self.seed, x, z);
        plan.sample(local, floor, self.sea, r, self.water_v1).1
    }
}
