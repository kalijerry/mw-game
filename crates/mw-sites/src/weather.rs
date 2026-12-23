//! 5 档确定性风化与生态侵蚀管线（Pass E）及站点级安全性兜底（Pass F）。
//!
//! 全部判断基于纯世界坐标散列，严禁依赖区块加载顺序；
//! 严格保护 `UNBREAKABLE` 契约方块、受保护 `Fixture` 与主路径必需攀爬阶梯。

use crate::foundation::within_heat_radius_2;
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::plan::Tier;
pub use crate::safety::{guard_chunk_safety, FIXTURE_TAG_PROTECTED};
use mw_world::BlockId;
use mw_worldgen::biome::Biome;
use mw_worldgen::hash::{below, hash3_versioned};
use std::collections::{BTreeMap, BTreeSet};

const WEATHER_VERSION: u32 = 1;
const SALT_CRACK: u32 = 0xEA71_0001;
const SALT_MOSS: u32 = 0xEA71_0002;
const SALT_FLORA: u32 = 0xEA71_0003;
const SALT_COLLAPSE: u32 = 0xEA71_0004;
const SALT_SOOT: u32 = 0xEA71_0005;
const SALT_ROOT: u32 = 0xEA71_0006;

/// 5 档建筑老化与生态风化曲线。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AgeProfile {
    /// 完好如新（几乎无风化）。
    Intact,
    /// 有人居住（轻微烟熏与磨损）。
    LivedIn,
    /// 风化斑驳（裂纹、苔石、少量碎石与垂藤）。
    Weathered,
    /// 半坍塌遗迹（明显缺口、碎石堆与植物）。
    Ruined,
    /// 过度生长（大量苔藓、垂藤与穿顶根系）。
    Overgrown,
}

impl AgeProfile {
    /// 按层级与站点标识确定性地分配默认风化档位。
    pub fn default_for(tier: Tier, id: u64) -> Self {
        match tier {
            Tier::Village if id & 3 == 0 => AgeProfile::Intact,
            Tier::Village => AgeProfile::LivedIn,
            Tier::Outpost => AgeProfile::Weathered,
            Tier::Tower if id & 1 == 0 => AgeProfile::Weathered,
            Tier::Tower => AgeProfile::Ruined,
            Tier::Dungeon | Tier::Wonder if id % 3 == 0 => AgeProfile::Ruined,
            Tier::Dungeon | Tier::Wonder => AgeProfile::Overgrown,
        }
    }

    const fn params(self) -> (u64, u64, u64, u64, u64, u64) {
        // (crack_pm, moss_pm, vine_pm, flora_pm, collapse_pm, root_pm)
        match self {
            AgeProfile::Intact => (0, 0, 0, 0, 0, 0),
            AgeProfile::LivedIn => (40, 50, 0, 20, 0, 0),
            AgeProfile::Weathered => (180, 220, 120, 120, 40, 0),
            AgeProfile::Ruined => (320, 300, 200, 220, 140, 80),
            AgeProfile::Overgrown => (260, 520, 360, 340, 100, 180),
        }
    }
}

/// 风化与安全兜底上下文。
pub struct WeatherCtx<'a> {
    /// 世界种子。
    pub seed: i64,
    /// 风化档位。
    pub age: AgeProfile,
    /// 主导生态。
    pub biome: Biome,
    /// 调色板（含可选 `late_cave` 洞穴方块）。
    pub palette: &'a BlockPalette,
    /// 受保护设施坐标（严禁风化/安全 pass 覆盖）。
    pub protected_positions: BTreeSet<[i64; 3]>,
    /// 必需攀爬路径坐标（屋顶坍塌严禁切断）。
    pub required_path: BTreeSet<[i64; 3]>,
    /// 炉灶/火源坐标（周边烟熏灼痕 + 半径 2 格内禁雪）。
    pub hearth_positions: Vec<[i64; 3]>,
    /// 允许保留重力方块的陷阱区列表 `[min, max]`。
    pub trap_gravity_zones: Vec<[[i64; 3]; 2]>,
    /// 非淹没校验用室内包围盒 `[min, max]`。
    pub interior_bounds: Option<[[i64; 3]; 2]>,
    /// 是否为有意设计成淹没状态的区域。
    pub flooded: bool,
    /// 是否位于地下潮湿环境（启用可选 `late_cave` 优先叠加）。
    pub underground: bool,
}

impl<'a> WeatherCtx<'a> {
    /// 以默认安全参数构造风化上下文。
    pub fn new(seed: i64, age: AgeProfile, biome: Biome, palette: &'a BlockPalette) -> Self {
        Self {
            seed,
            age,
            biome,
            palette,
            protected_positions: BTreeSet::new(),
            required_path: BTreeSet::new(),
            hearth_positions: Vec::new(),
            trap_gravity_zones: Vec::new(),
            interior_bounds: None,
            flooded: false,
            underground: false,
        }
    }

    pub(crate) fn is_protected(&self, pos: [i64; 3], block: BlockId) -> bool {
        self.protected_positions.contains(&pos) || self.palette.weather.is_unbreakable(block)
    }

    pub(crate) fn in_trap_zone(&self, pos: [i64; 3]) -> bool {
        self.trap_gravity_zones.iter().any(|&[mn, mx]| {
            pos[0] >= mn[0]
                && pos[0] <= mx[0]
                && pos[1] >= mn[1]
                && pos[1] <= mx[1]
                && pos[2] >= mn[2]
                && pos[2] <= mx[2]
        })
    }

    fn is_cold(&self) -> bool {
        matches!(self.biome, Biome::Tundra | Biome::Taiga | Biome::SnowRidge)
    }
}

fn is_weatherable_stone(p: &BlockPalette, id: BlockId) -> bool {
    id == p.stone
        || id == p.cobble
        || id == p.ruin_brick
        || id == p.weather.limestone
        || id == p.weather.sandstone
        || id == p.weather.deep_stone
}

/// 对站点体素图执行 Pass E（5 类确定性风化）与 Pass F（重力块、非淹没、不可破坏保护）。
pub fn apply_site_weather_and_safety(
    grid: &mut BTreeMap<[i64; 3], (Pass, BlockId)>,
    ctx: &WeatherCtx<'_>,
) {
    let (crack_pm, moss_pm, vine_pm, flora_pm, collapse_pm, root_pm) = ctx.age.params();
    let (p, w) = (ctx.palette, &ctx.palette.weather);
    let min_y = grid.keys().map(|k| k[1]).min().unwrap_or(0);
    let max_y = grid.keys().map(|k| k[1]).max().unwrap_or(-1);
    if min_y > max_y {
        return;
    }
    let snapshot: Vec<([i64; 3], Pass, BlockId)> =
        grid.iter().map(|(&k, &(ps, b))| (k, ps, b)).collect();
    let (mut additions, mut updates) = (Vec::new(), Vec::new());

    for (pos, pass, block) in snapshot {
        let [x, y, z] = pos;
        if ctx.is_protected(pos, block) {
            continue;
        }
        if !ctx.in_trap_zone(pos) {
            if let Some(solid_sub) = w.falling_replacement(block) {
                updates.push((pos, Pass::Safety, solid_sub));
                continue;
            }
        }
        if !ctx.flooded && w.is_fluid(block) {
            updates.push((pos, Pass::Safety, p.air));
            continue;
        }
        if block == p.air || pass == Pass::Fixtures || pass == Pass::Excavate {
            continue;
        }
        if !ctx.hearth_positions.is_empty()
            && within_heat_radius_2(pos, &ctx.hearth_positions)
            && is_weatherable_stone(p, block)
        {
            let h = hash3_versioned(WEATHER_VERSION, ctx.seed, SALT_SOOT, x, y, z);
            if below(h, 1000) < 420 {
                let scorch = [w.cooled_basalt, w.deep_stone, w.coal_block][(h % 3) as usize];
                updates.push((pos, Pass::Weathering, scorch));
                continue;
            }
        }
        if collapse_pm > 0
            && y >= max_y - 1
            && pass == Pass::Shell
            && !ctx.required_path.contains(&pos)
            && !ctx.required_path.contains(&[x, y + 1, z])
        {
            let h = hash3_versioned(WEATHER_VERSION, ctx.seed, SALT_COLLAPSE, x, y, z);
            if below(h, 1000) < collapse_pm {
                updates.push((pos, Pass::Weathering, p.air));
                if root_pm > 0
                    && below(
                        hash3_versioned(WEATHER_VERSION, ctx.seed, SALT_ROOT, x, y, z),
                        1000,
                    ) < root_pm
                {
                    for dy in 1..=(1 + below(h >> 8, 3) as i64) {
                        additions.push(([x, y - dy, z], Pass::Weathering, w.log));
                    }
                }
                continue;
            }
        }
        if crack_pm > 0 && (block == p.ruin_brick || block == p.cobble || block == p.stone) {
            let h = hash3_versioned(WEATHER_VERSION, ctx.seed, SALT_CRACK, x, y, z);
            if below(h, 1000) < crack_pm {
                let cracked = if block == p.ruin_brick {
                    p.ruin_brick_cracked
                } else {
                    p.cobble
                };
                updates.push((pos, Pass::Weathering, cracked));
                additions.push(([x, y - 1, z], Pass::Weathering, p.cobble));
                continue;
            }
        }
        let damp = ctx.underground
            || matches!(
                ctx.biome,
                Biome::Wetland | Biome::Riverbank | Biome::Rainforest | Biome::SteamForest
            );
        if moss_pm > 0 && is_weatherable_stone(p, block) && (damp || y <= min_y + 2) {
            let h = hash3_versioned(WEATHER_VERSION, ctx.seed, SALT_MOSS, x, y, z);
            if below(h, 1000) < moss_pm {
                let moss = if ctx.underground {
                    p.late_cave
                        .and_then(|c| c.cave_moss)
                        .unwrap_or(w.moss_stone)
                } else {
                    w.moss_stone
                };
                updates.push((pos, Pass::Weathering, moss));
            }
        }
        if grid.get(&[x, y - 1, z]).is_none_or(|&(_, b)| b == p.air) {
            let hv = hash3_versioned(WEATHER_VERSION, ctx.seed, SALT_MOSS ^ 0x55, x, y, z);
            if ctx.underground {
                if let Some(stala) = p.late_cave.and_then(|c| c.stalactite) {
                    if below(hv, 1000) < moss_pm.max(150) {
                        additions.push(([x, y - 1, z], Pass::Weathering, stala));
                    }
                }
            } else if vine_pm > 0 && below(hv, 1000) < vine_pm {
                additions.push(([x, y - 1, z], Pass::Weathering, w.leaf_vine));
            }
        }
        let above = [x, y + 1, z];
        if grid.get(&above).is_none_or(|&(_, b)| b == p.air) {
            if ctx.is_cold() && !within_heat_radius_2(above, &ctx.hearth_positions) {
                additions.push((above, Pass::Weathering, p.snow_layer));
            } else if flora_pm > 0 && pass == Pass::Foundation {
                let hf = hash3_versioned(WEATHER_VERSION, ctx.seed, SALT_FLORA, x, y, z);
                if below(hf, 1000) < flora_pm {
                    let plant = if ctx.underground {
                        p.late_cave
                            .and_then(|c| c.glow_mushroom.or(c.cave_crystal).or(c.stalagmite))
                            .unwrap_or(
                                [w.glow_fern, w.spore_bulb, w.deep_glow_lichen][(hf % 3) as usize],
                            )
                    } else if (hf & 1) == 0 {
                        w.fern
                    } else {
                        w.tall_grass
                    };
                    additions.push((above, Pass::Weathering, plant));
                }
            }
        }
    }
    for (pos, ps, b) in updates {
        if let Some(&(_, cur)) = grid.get(&pos) {
            if !ctx.is_protected(pos, cur) {
                grid.insert(pos, (ps, b));
            }
        }
    }
    for (pos, ps, b) in additions {
        if grid.get(&pos).is_none_or(|&(_, cur)| cur == p.air)
            && !ctx.protected_positions.contains(&pos)
        {
            grid.insert(pos, (ps, b));
        }
    }
}
