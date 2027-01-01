//! 结构脱离簇的单轴倾倒与整簇下落。位姿只由当前状态决定，不保留接触缓存。
mod arc;
mod codec;
mod impact;
mod shape;

use crate::{Catalog, GravitySample, Stop, FIXED_DT, LOOSE_CELLS};
pub use impact::CollapseImpact;
use impact::Contacts;
use mw_world::{BlockAccess, BlockId, BlockPos, Coord};
use shape::{Hinge, Turn};

type Cell = (BlockPos, BlockId);

// 与载具线速度上限对齐，最快的角点每步也移动不到一格。
const SPEED_LIMIT: f64 = 100.0;

#[derive(Clone, Copy, Debug, Default)]
struct Motion {
    // 半角正切，0 竖直，1 水平，避免逐步累乘旋转矩阵。
    tilt: f64,
    spin: f64,
    fallen: f64,
    speed: f64,
    finished: bool,
}

/// 单个权威结构刚体。由宿主在格子移除成功后接管，交接失败则丢弃预检结果。
/// 与沙砾下落体分开，不写地形、不生成装饰碎块，也不重复注册到车队。
#[derive(Debug)]
pub struct CollapseBody {
    cells: Vec<Cell>,
    mass: f64,
    hinge: Option<Hinge>,
    // 竖落或完全倒平后，各竖列每段的最低格。
    bottom: Vec<usize>,
    motion: Motion,
}

impl CollapseBody {
    /// 预检整簇并计算质量、惯量与碰撞边界。普通下坠传 `None`。
    /// 倾倒传刚拆除的基座格，假设底格背向偏重侧的断边临时铰接，倒平即脱开。
    ///
    /// # Errors
    /// 空簇、重复格、连通性或规模不合法、不可搬运材质或基座不在底面下方时拒绝。
    pub fn new(
        cells: &[(BlockPos, BlockId)],
        catalog: &Catalog,
        pivot: Option<BlockPos>,
    ) -> Result<Self, Stop> {
        shape::build(cells, catalog, pivot)
    }

    /// 已终止，不再触发碰撞。
    #[must_use]
    pub fn finished(&self) -> bool {
        self.motion.finished
    }

    /// 关于断边的世界系角动量。直落、倒平或停止时为零。
    #[must_use]
    pub fn angular_momentum(&self) -> [f64; 3] {
        self.hinge.as_ref().map_or([0.0; 3], |h| {
            let l = h.inertia * self.motion.spin * h.sign as f64;
            if h.along_z {
                [l, 0.0, 0.0]
            } else {
                [0.0, 0.0, -l]
            }
        })
    }

    /// 逐格给出原世界坐标、方块与当前世界中心，顺序不受输入排列影响。
    pub fn centers(&self) -> impl Iterator<Item = (BlockPos, BlockId, [f64; 3])> + '_ {
        let turn = Turn::at(self.motion.tilt);
        self.cells.iter().map(move |&(p, block)| {
            let mut at = [p.x, p.y, p.z].map(|v| v as f64 + 0.5);
            if let Some(h) = &self.hinge {
                let [x, y] = h.center(p);
                let [u, v] = turn.rotate([x, y]);
                at[if h.along_z { 2 } else { 0 }] += (u - x) * h.sign as f64;
                at[1] += v - y;
            }
            at[1] -= self.motion.fallen;
            (p, block, at)
        })
    }

    /// 推进一个 120 Hz 物理步。只在首次撞击时返回权威结果，宿主决定如何提交。
    /// 结构按世界竖直方向承重，倾倒时重力矩为质量、重力与当前水平力臂之积。
    ///
    /// # Errors
    /// 未加载返回 [`Stop::Unloaded`]，非向下的重力场或坐标越界返回 [`Stop::OutOfRange`]。
    /// 旋转壳已与地形重叠返回 [`Stop::Crowded`]。出错时不改变状态，宿主可稍后重试。
    pub fn step<W: BlockAccess + ?Sized>(
        &mut self,
        world: &W,
        catalog: &Catalog,
        gravity: GravitySample,
    ) -> Result<Option<CollapseImpact>, Stop> {
        if self.finished() {
            return Ok(None);
        }
        let [gx, gy, gz] = gravity.accel;
        if !gy.is_finite() || gy > 0.0 || gx != 0.0 || gz != 0.0 {
            return Err(Stop::OutOfRange);
        }
        let mut next = self.motion;
        let hit = if let Some(h) = self.hinge.as_ref().filter(|_| next.tilt < 1.0) {
            self.topple(h, world, catalog, -gy, &mut next)?
        } else {
            self.drop_step(world, catalog, -gy, &mut next)?
        };
        let result = if let Some((contacts, momentum)) = hit {
            next.finished = true;
            next.spin = 0.0;
            next.speed = 0.0;
            Some(self.impact(world, contacts, momentum, next)?)
        } else {
            None
        };
        self.motion = next;
        Ok(result)
    }

    fn topple<W: BlockAccess + ?Sized>(
        &self,
        h: &Hinge,
        world: &W,
        catalog: &Catalog,
        g: f64,
        next: &mut Motion,
    ) -> Result<Option<(Contacts, f64)>, Stop> {
        let [arm, height] = Turn::at(next.tilt).rotate(h.centroid);
        let scale = g * self.mass / h.inertia;
        if !scale.is_finite() {
            return Err(Stop::OutOfRange);
        }
        let limit = SPEED_LIMIT / h.radius;
        let half = (next.spin + 0.5 * FIXED_DT * scale * arm).min(limit);
        let dt = 0.5 * FIXED_DT * half;
        let end = ((next.tilt + dt) / (1.0 - next.tilt * dt)).min(1.0);
        if end == next.tilt {
            return Ok(None);
        }
        let hit = self.sweep_arc(h, world, catalog, end)?;
        next.tilt = hit.as_ref().map_or(end, |c| c.progress);
        // 按实际下降量换算转动动能，截到首次接触的角度，不把余下时间的重力功算进撞击。
        let [arm, y] = Turn::at(next.tilt).rotate(h.centroid);
        let energy = next.spin * next.spin + 2.0 * scale * (height - y).max(0.0);
        next.spin = energy.sqrt().min(limit);
        if let Some(hit) = hit {
            return Ok(Some((hit, next.spin * h.inertia)));
        }
        if next.tilt == 1.0 {
            next.speed = (arm * next.spin).min(SPEED_LIMIT);
            next.spin = 0.0;
        }
        Ok(None)
    }

    fn drop_step<W: BlockAccess + ?Sized>(
        &self,
        world: &W,
        catalog: &Catalog,
        g: f64,
        next: &mut Motion,
    ) -> Result<Option<(Contacts, f64)>, Stop> {
        let speed = (next.speed + g * FIXED_DT).min(SPEED_LIMIT);
        let end = next.fallen + (speed + next.speed) * 0.5 * FIXED_DT;
        if end == next.fallen {
            return Ok(None);
        }
        // 只扫每段前缘。即使跨过格面，也先查本步起点所在层，防止重载后漏撞。
        let mut block_at = probe(world);
        for d in next.fallen.floor() as Coord..=end.floor() as Coord {
            let mut hit = None;
            for &i in &self.bottom {
                let at = self.aligned(self.cells[i].0, d + 1)?;
                let block = block_at(at).ok_or(Stop::Unloaded(at))?;
                if catalog.solid(block) {
                    self.contact(&mut hit, catalog, at, i, (d as f64, 1.0));
                }
            }
            if let Some(hit) = hit {
                let distance = (d as f64 - next.fallen).max(0.0);
                let v = (next.speed * next.speed + 2.0 * g * distance)
                    .sqrt()
                    .min(speed);
                next.fallen += distance;
                return Ok(Some((hit, self.mass * v)));
            }
        }
        next.speed = speed;
        next.fallen = end;
        Ok(None)
    }
}

// 每步只缓存邻近八个区块的只读引用，不跨步持有。未加载或没有区块快路径的视图逐格查询。
fn probe<W: BlockAccess + ?Sized>(world: &W) -> impl FnMut(BlockPos) -> Option<BlockId> + '_ {
    let mut cache = [None; 8];
    move |at: BlockPos| {
        let p = at.chunk();
        let index = ((p.x & 1) | ((p.y & 1) << 1) | ((p.z & 1) << 2)) as usize;
        let chunk = match cache[index] {
            Some((key, value)) if key == p => value,
            _ => {
                let value = world.chunk_ref(p);
                cache[index] = Some((p, value));
                value
            }
        };
        match chunk {
            Some(c) => Some(c.get(at.local())),
            None => world.real_block(at),
        }
    }
}
