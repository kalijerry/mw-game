//! 按大陆规划山系与水系，提供近景和远景共用的逐列地表真值。
//!
//! 只在局部坐标中进行地貌运算。每个规划区外缘都沉入连续的全局海床，
//! 因而相邻区可以独立预取、并发生成或丢弃后重建。

mod coast;
mod drainage;
mod hydrology;
pub use hydrology::{FlowNode, HydroProbe};
mod relief;
mod sample;

use crate::hash::{below, hash2_versioned};
use mw_world::Coord;
use std::collections::VecDeque;
use std::sync::{Arc, OnceLock, RwLock};

/// 主要成山过程。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// 褶皱隆起与高山冰斗。
    Alpine,
    /// 冰川沿汇流谷下切到海面以下。
    Fjord,
    /// 易溶岩层差异风化，残留陡峭峰林。
    Karst,
}

/// 一类大陆的生成参数。高度、间距和直径都以格为单位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recipe {
    /// 主导地貌。
    pub shape: Shape,
    /// 选择权重，1 至 1_000_000。
    pub weight: u32,
    /// 含陆架的直径，1024 至 32768。
    pub size: Coord,
    /// 山体起伏，64 至 2048。
    pub relief: Coord,
    /// 侵蚀强度百分数。
    pub erosion: u32,
    /// 降水百分数，零时没有内陆水体。
    pub rain: u32,
    /// 雪线高出海面的格数，0 至 2048。
    pub snow_line: Coord,
    /// 脊线或峰林的典型间距，64 至 4096。
    pub spacing: Coord,
}

/// 单个水平位置的剖面。所有高度都是格子本身的世界坐标。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Column {
    /// 最高实心格。
    pub bed: Coord,
    /// 最高水格，有水时严格高于地面。
    pub water: Option<Coord>,
    /// 表土厚度，包括最上方一格。
    pub soil: u8,
    /// 岩石裸露。
    pub rock: bool,
    /// 干燥地面有积雪。
    pub snow: bool,
    /// 在输入配方表中的下标。
    pub recipe: usize,
    /// 河道水面。
    pub river: bool,
    /// 汇水洼地的湖面。
    pub lake: bool,
    /// 含河道的过水带和接近溢流高度的湖岸，不能作为聚落地基。
    pub floodway: bool,
}

const LIMIT: usize = 16;
const CELLS: usize = 96;
const SIDE: usize = CELLS + 1;
type Key = [Coord; 2];
type Slot = Arc<OnceLock<Plan>>;

#[derive(Debug)]
struct Plan {
    seed: i64,
    recipe: usize,
    nodes: Vec<drainage::Node>,
}

/// 可在多个工作线程间共享的只读地形定义和按需生成的大陆缓存。
#[derive(Clone, Debug)]
pub struct Atlas {
    seed: i64,
    sea: Coord,
    span: Coord,
    offset: Coord,
    warp: Option<coast::Warp>,
    water_v1: bool,
    total: u64,
    recipes: Arc<[Recipe]>,
    cache: Arc<RwLock<VecDeque<(Key, Slot)>>>,
}

impl Atlas {
    /// 检查参数后建立空缓存，不提前生成任何大陆。
    pub fn new(seed: i64, sea: Coord, recipes: Vec<Recipe>) -> Result<Self, String> {
        if !(Coord::MIN + 4096..=Coord::MAX - 4096).contains(&sea) {
            return Err("海面上下至少需要各留出 4096 格".into());
        }
        let mut total = 0u64;
        let mut span = 0;
        for (i, r) in recipes.iter().enumerate() {
            if !(1..=1_000_000).contains(&r.weight)
                || !(1024..=32768).contains(&r.size)
                || !(64..=2048).contains(&r.relief)
                || r.erosion > 100
                || r.rain > 100
                || !(0..=2048).contains(&r.snow_line)
                || !(64..=4096).contains(&r.spacing)
            {
                return Err(format!("大陆配方 {i} 参数越界"));
            }
            total = total
                .checked_add(u64::from(r.weight))
                .ok_or("大陆权重之和溢出")?;
            span = span.max(r.size);
        }
        if total == 0 {
            return Err("至少需要一个大陆配方".into());
        }
        let mut atlas = Self {
            seed,
            sea,
            span,
            offset: 0,
            warp: None,
            water_v1: false,
            total,
            recipes: recipes.into(),
            cache: Arc::default(),
        };
        let home = atlas.recipes[atlas.choose([0, 0])].size;
        atlas.offset = span / 2 - (home / 2 - home / 5);
        Ok(atlas)
    }

    pub(crate) fn with_coast_warp(mut self, strength: u32) -> Self {
        self.warp = (strength != 0).then(|| coast::Warp::new(self.seed, self.span, strength));
        self
    }

    fn locate(&self, x: Coord, z: Coord) -> (Key, Key) {
        if let Some(warp) = &self.warp {
            return warp.locate(x, z, self.offset, self.span);
        }
        // 先拆分商和余数，再把原点移到山麓，避免对极端世界坐标直接加偏移。
        let split = |v: Coord, offset| {
            let r = v.rem_euclid(self.span) + offset;
            (
                v.div_euclid(self.span) + r / self.span,
                r % self.span - self.span / 2,
            )
        };
        let (a, u) = split(x, self.offset);
        let (b, v) = split(z, self.span / 2);
        ([a, b], [u, v])
    }

    fn choose(&self, [x, z]: Key) -> usize {
        let mut draw = below(hash2_versioned(3, self.seed, 0x1101, x, z), self.total);
        self.recipes
            .iter()
            .position(|r| {
                let w = u64::from(r.weight);
                if draw < w {
                    return true;
                }
                draw -= w;
                false
            })
            .unwrap()
    }

    fn build(&self, [x, z]: Key) -> Plan {
        let seed = hash2_versioned(3, self.seed, 0x1100, x, z) as i64;
        let recipe = self.choose([x, z]);
        let r = self.recipes[recipe];
        let heights = relief::uplift(seed, r);
        Plan {
            seed,
            recipe,
            nodes: drainage::plan(heights, r),
        }
    }

    fn region(&self, key: Key) -> Slot {
        // 只在查找和淘汰槽位时持锁。不同大陆可以并行规划，同一槽只初始化一次。
        let recent = self
            .cache
            .read()
            .unwrap()
            .front()
            .filter(|(k, _)| *k == key)
            .map(|(_, s)| s.clone());
        let slot = recent.unwrap_or_else(|| {
            let mut entries = self.cache.write().unwrap();
            let slot = if let Some(i) = entries.iter().position(|(k, _)| *k == key) {
                entries.remove(i).unwrap().1
            } else {
                if entries.len() == LIMIT {
                    entries.pop_back();
                }
                Slot::default()
            };
            entries.push_front((key, slot.clone()));
            slot
        });
        slot.get_or_init(|| self.build(key));
        slot
    }

    /// 在调用方分配的工作线程上预取指定列所在大陆。
    pub fn prefetch(&self, x: Coord, z: Coord) {
        self.region(self.locate(x, z).0);
    }

    /// 当前保留的大陆槽位数，包括正在规划的槽位，最多 16 个。
    pub fn cached_regions(&self) -> usize {
        self.cache.read().unwrap().len()
    }

    /// 估计侵蚀前的海拔，只用于高空概览和决定加密范围。
    /// 不访问大陆缓存或计算河湖。交接带、水面与可站立位置必须用 [Self::column]。
    pub fn overview(&self, x: Coord, z: Coord) -> Coord {
        self.overview_with_recipe(x, z).0
    }

    /// 高空概览的估计高程与所属大陆的配方下标。两者来自同一次区域定位。
    pub fn overview_with_recipe(&self, x: Coord, z: Coord) -> (Coord, usize) {
        let (key, local) = self.locate(x, z);
        let seed = hash2_versioned(3, self.seed, 0x1100, key[0], key[1]) as i64;
        let recipe = self.choose(key);
        let r = self.recipes[recipe];
        let floor = relief::ocean(self.seed, x, z);
        if local.iter().any(|v| v.abs() * 2 >= r.size) {
            return (relief::absolute(self.sea, floor), recipe);
        }
        let [u, v] = Plan::grid(seed, local, r.size);
        let extent = CELLS as Coord * relief::UNIT;
        let axis = |p| (p - extent / 2) * r.size / extent;
        let bed = relief::bed(seed, r, axis(u), axis(v));
        (relief::absolute(self.sea, bed.max(floor)), recipe)
    }

    /// 采样世界列，独立于区块边长、视距和调用次序。
    pub fn column(&self, x: Coord, z: Coord) -> Column {
        let (key, local) = self.locate(x, z);
        let slot = self.region(key);
        let plan = slot.get().unwrap();
        let r = self.recipes[plan.recipe];
        let floor = relief::ocean(self.seed, x, z);
        plan.sample(local, floor, self.sea, r, self.water_v1).0
    }

    /// 由近及远搜索原点附近的低地，返回脚下实心格上方的 [x, y, z]。
    /// 仅检查地形，宿主仍需排除后续生成的植被、建筑或其他障碍。
    pub fn spawn_candidate(&self) -> Option<[Coord; 3]> {
        for radius in 0..=64 as Coord {
            for a in -radius..=radius {
                for [x, z] in [[a, radius], [-a, -radius], [radius, a], [-radius, -a]] {
                    let step = if radius <= 32 {
                        8
                    } else {
                        (self.span / 192).max(8)
                    };
                    let (x, z) = (x * step, z * step);
                    let c = self.column(x, z);
                    if c.water.is_some() || c.rock || !(2..=48).contains(&(c.bed - self.sea)) {
                        continue;
                    }
                    if (-2..=2).all(|dx| {
                        (-2..=2).all(|dz| {
                            let n = self.column(x + dx, z + dz);
                            n.water.is_none() && n.bed.abs_diff(c.bed) <= 1
                        })
                    }) {
                        return Some([x, c.bed + 1, z]);
                    }
                }
            }
        }
        None
    }
}
