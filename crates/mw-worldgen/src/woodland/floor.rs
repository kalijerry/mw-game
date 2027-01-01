//! 林下植物与刷怪节奏。树冠投影由相交树木重建，不读取相邻区块。

use super::{Forest, MAX_REACH};
use crate::access::{ChunkAccess, SIZE};
use crate::decor::Flora;
use crate::hash::{below, hash2};
use crate::mountains::Surface;
use crate::GenCtx;
use mw_world::Coord;

/// 单列生境。各量都是 0 到 100 的相对强度。
#[derive(Clone, Copy, Debug, Default)]
pub struct Habitat {
    /// 叶层遮阴。
    pub shade: u8,
    /// 配方降水。
    pub rain: u8,
    /// 根系接近地下水、河流或湖泊的程度。
    pub moisture: u8,
    /// 邻列高于本列形成的洼地。
    pub hollow: u8,
    /// 按土层厚度与土质折算的肥力。
    pub soil: u8,
}

/// 按每千个空位置计算各类植物的期望数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Weights {
    /// 向阳草本。
    pub grass: u16,
    /// 观花植物。
    pub flowers: u16,
    /// 湿生蕨类。
    pub fern: u16,
    /// 阴湿处的苔藓。
    pub moss: u16,
    /// 林缘灌木。
    pub shrubs: u16,
}

impl Habitat {
    /// 先算适生度，再受地貌总覆盖率约束；增加遮阴会用蕨苔替代向阳花草。
    pub fn weights(self, vegetation: u8) -> Weights {
        let [shade, rain, water, hollow, soil] =
            [self.shade, self.rain, self.moisture, self.hollow, self.soil]
                .map(|v| u16::from(v.min(100)));
        let sun = 100 - shade;
        let cover = |w: u16| w * u16::from(vegetation.min(100)) / 100;
        Weights {
            grass: cover(30 + sun + rain / 3 + water / 3 + soil / 2),
            flowers: cover(sun / 3 + rain / 5 + soil / 8),
            fern: cover((shade * 3 + rain + water * 2 + hollow + soil) / 5),
            moss: cover((shade * 2 + water + hollow + rain) / 6),
            shrubs: cover((sun + soil + water + rain) / 5),
        }
    }
}

// 一层树叶遮去约四分之一日照。敌怪先服从原有光照、难度与名额规则；
// 林冠遮阴仅收紧已获准的自然刷新，夜间保留探索压力。
pub fn shade_percent(layers: u8) -> u8 {
    layers.saturating_mul(24).min(100)
}

/// 由树叶层数、昼夜及宿主的确定性掷点（0 到 999）筛选自然敌怪。
pub fn hostile_allowed(layers: u8, night: bool, roll: u64) -> bool {
    let penalty = u64::from(shade_percent(layers)) * if night { 2 } else { 10 };
    roll < 1000 - penalty
}

fn site(ctx: &GenCtx, c: Surface, x: Coord, z: Coord, shade: u8, sea: Coord) -> Habitat {
    let p = ctx.palette;
    let mut water = (100 - (c.bed - sea).abs() * 5).max(0);
    let mut height = 0;
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        for dist in [3, 8] {
            let nx = x.saturating_add(dx * dist);
            let nz = z.saturating_add(dz * dist);
            let Some(n) = ctx.height.land_column(nx, nz) else {
                continue;
            };
            if dist == 3 {
                height += (n.bed - c.bed).clamp(-4, 4);
            }
            if n.level > n.bed {
                water = water.max(112 - dist * 4 - (c.bed - n.level).abs() * 5);
            }
        }
    }
    let fertility = if [p.sand, p.red_sand, p.gravel].contains(&c.top) {
        20
    } else if c.top == p.dirt {
        75
    } else {
        100
    };
    Habitat {
        shade,
        rain: c.rain,
        moisture: water as u8,
        hollow: (height * 10).clamp(0, 100) as u8,
        soil: fertility.min(c.soil.saturating_mul(24)),
    }
}

impl Forest {
    fn shade(&self, ctx: &GenCtx, x: Coord, z: Coord) -> [u8; (SIZE * SIZE) as usize] {
        let mut layers = [0u8; (SIZE * SIZE) as usize];
        self.overlap(ctx, x, z, |s| {
            let ax = s.tree.x - x;
            let az = s.tree.z - z;
            debug_assert!(ax >= -MAX_REACH && az >= -MAX_REACH);
            for &[dx, dy, dz] in &s.model.leaves {
                let (u, v) = (ax + dx, az + dz);
                if (0..SIZE).contains(&u) && (0..SIZE).contains(&v) {
                    let i = (v * SIZE + u) as usize;
                    if layers[i] < 5
                        && s.tree.base_y + dy > ctx.height.surface(ctx.seed, x + u, z + v)
                    {
                        layers[i] += 1;
                    }
                }
            }
        });
        layers
    }

    pub(crate) fn understory(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let Some(map) = ctx.height.mountains() else {
            return;
        };
        if oy > map.tree_line() + 1 || oy.saturating_add(SIZE) <= map.sea {
            return;
        }
        if ctx
            .height
            .surface_bounds(ctx.seed, ox, oz)
            .is_some_and(|(lo, hi)| oy > hi + 1 || oy.saturating_add(SIZE) <= lo + 1)
        {
            return;
        }
        let p = ctx.palette;
        let mut shade = None;
        for v in 0..SIZE {
            for u in 0..SIZE {
                let (x, z) = (ox + u, oz + v);
                let Some(c) = ctx.height.land_column(x, z) else {
                    continue;
                };
                let y = c.bed + 1;
                if c.vegetation == 0 || c.level != c.bed || chunk.get(x, y, z) != Some(p.air) {
                    continue;
                }
                let h = hash2(self.seed, 0x3507, x, z);
                let mut roll = below(h, 1000) as u16;
                if roll >= u16::from(c.vegetation) * 7 {
                    continue;
                }
                let layers = shade.get_or_insert_with(|| self.shade(ctx, ox, oz));
                let shade = shade_percent(layers[(v * SIZE + u) as usize]);
                let w = site(ctx, c, x, z, shade, map.sea).weights(c.vegetation);
                let plant = |a, b| p.decor.flora(if h & 1 == 0 { a } else { b });
                for (rate, id) in [
                    (w.grass, plant(Flora::TallGrass, Flora::GrassTuft)),
                    (w.flowers, plant(Flora::BloomGold, Flora::BloomBlue)),
                    (w.fern, p.decor.flora(Flora::Fern)),
                    (w.moss, p.specialty[2]),
                    (w.shrubs, plant(Flora::Shrub, Flora::BerryBush)),
                ] {
                    if roll < rate {
                        chunk.set(x, y, z, id);
                        break;
                    }
                    roll -= rate;
                }
            }
        }
    }
}
