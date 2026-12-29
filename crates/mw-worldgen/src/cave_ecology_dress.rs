//! 六大地下特色洞穴生态的单格地表/顶棚装饰与裂隙脆冰填充辅助函数。
//!
//! 全部散列显式绑定 `version = 2`（salt `0xEF4..=0xEF5`），全程整数运算，
//! 无可选方块时通过 [`CaveEcologyBlocks`] 平滑回退至基础调色板方块。

use crate::access::ChunkAccess;
use crate::cave_ecology_blocks::CaveEcologyBlocks;
use crate::cave_zones::CaveBiome;
use crate::hash::{below, hash3_versioned};
use crate::palette::{BlockId, Palette};

const ECO_VER: u32 = 2;
/// 生态装饰随机盐值（`version = 2`）。
pub const SALT_ECOLOGY_DECOR: u32 = 0xEF4;
/// 浅池、硫池与裂隙桥位盐值（`version = 2`）。
pub const SALT_ECOLOGY_POOL: u32 = 0xEF5;
/// 冰锥最大悬垂长度。
pub const ICICLE_MAX_LEN: i64 = 5;

fn is_solid_rock_or_ice(c: &dyn ChunkAccess, p: &Palette, x: i64, y: i64, z: i64) -> bool {
    c.get(x, y, z)
        .is_some_and(|b| b != p.air && b != p.water && b != p.lava.source)
}

fn roll(seed: i64, salt: u32, x: i64, y: i64, z: i64, n: u64) -> bool {
    below(hash3_versioned(ECO_VER, seed, salt, x, y, z), n) == 0
}

pub(crate) fn dress_cell(
    seed: i64,
    p: &Palette,
    eco: &CaveEcologyBlocks,
    c: &mut dyn ChunkAccess,
    biome: CaveBiome,
    (x, y, z): (i64, i64, i64),
) {
    let floor = is_solid_rock_or_ice(c, p, x, y - 1, z);
    let ceil = is_solid_rock_or_ice(c, p, x, y + 1, z);
    let any_face = floor
        || ceil
        || is_solid_rock_or_ice(c, p, x - 1, y, z)
        || is_solid_rock_or_ice(c, p, x + 1, y, z)
        || is_solid_rock_or_ice(c, p, x, y, z - 1)
        || is_solid_rock_or_ice(c, p, x, y, z + 1);
    let h = hash3_versioned(ECO_VER, seed, SALT_ECOLOGY_DECOR, x, y, z);

    match biome {
        CaveBiome::Lush => {
            if floor && roll(seed, SALT_ECOLOGY_POOL, x, y - 1, z, 10) {
                c.set(x, y - 1, z, p.decor.clay);
                if roll(seed, SALT_ECOLOGY_DECOR, x, y, z, 3) {
                    c.set(x, y, z, eco.dripleaf_or(p));
                }
            } else if floor && roll(seed, SALT_ECOLOGY_DECOR, x, y - 1, z, 3) {
                c.set(x, y - 1, z, eco.moss_layer_or(p));
            } else if ceil && below(h, 24) == 0 {
                c.set(x, y, z, eco.spore_blossom_or(p));
            } else if ceil && below(h.rotate_left(8), 10) == 0 {
                let len = 1 + below(h.rotate_left(16), 4) as i64;
                for dy in 0..len {
                    if c.get(x, y - dy, z) == Some(p.air) {
                        c.set(x, y - dy, z, eco.glow_vine_or(p));
                    } else {
                        break;
                    }
                }
            }
        }
        CaveBiome::Dripstone => {
            if ceil && below(h, 9) == 0 {
                c.set(x, y + 1, z, eco.dripstone_block_or(p));
                let len = 1 + below(h.rotate_left(12), 4) as i64;
                for dy in 0..len {
                    if c.get(x, y - dy, z) == Some(p.air) {
                        c.set(x, y - dy, z, eco.dripstone_spike_or(p));
                    } else {
                        break;
                    }
                }
            } else if floor && below(h.rotate_left(24), 10) == 0 {
                c.set(x, y - 1, z, eco.dripstone_block_or(p));
                let len = 1 + below(h.rotate_left(32), 3) as i64;
                for dy in 0..len {
                    if c.get(x, y + dy, z) == Some(p.air) {
                        c.set(x, y + dy, z, eco.dripstone_spike_or(p));
                    } else {
                        break;
                    }
                }
            }
        }
        CaveBiome::Geode => {
            if floor && c.get(x, y - 1, z).is_some_and(|b| p.is_rock(b)) {
                let lining = if below(h, 5) == 0 {
                    eco.budding_crystal_or(p)
                } else if below(h.rotate_left(7), 2) == 0 {
                    eco.calcite_or(p)
                } else {
                    eco.smooth_basalt_or(p)
                };
                c.set(x, y - 1, z, lining);
            }
            if any_face && below(h.rotate_left(15), 8) == 0 {
                let stage = below(h.rotate_left(23), 4) as usize;
                c.set(x, y, z, eco.crystal_bud_or(stage, p));
            }
        }
        CaveBiome::DeepDark => {
            if floor && c.get(x, y - 1, z).is_some_and(|b| p.is_rock(b)) {
                c.set(x, y - 1, z, eco.soul_shale_or(p));
                let r = below(h, 120);
                if r < 2 {
                    c.set(x, y, z, eco.echo_sensor_or(p));
                } else if r == 2 {
                    c.set(x, y, z, eco.echo_shrieker_or(p));
                } else if r == 3 {
                    c.set(x, y, z, eco.echo_catalyst_or(p));
                }
            }
        }
        CaveBiome::Sulfur => {
            if floor && c.get(x, y - 1, z).is_some_and(|b| p.is_rock(b)) {
                if roll(seed, SALT_ECOLOGY_POOL, x, y, z, 14) {
                    c.set(x, y - 1, z, eco.potent_sulfur_or(p));
                    c.set(x, y, z, p.water);
                } else {
                    let rock = if below(h, 3) == 0 {
                        eco.cinnabar_or(p)
                    } else {
                        eco.sulfur_rock_or(p)
                    };
                    c.set(x, y - 1, z, rock);
                    if below(h.rotate_left(10), 18) == 0 {
                        c.set(x, y, z, eco.sulfur_spike_or(p));
                    }
                }
            } else if ceil && below(h.rotate_left(19), 18) == 0 {
                c.set(x, y, z, eco.sulfur_spike_or(p));
            }
        }
        CaveBiome::IceCrystal => {
            if floor && c.get(x, y - 1, z).is_some_and(|b| p.is_rock(b)) {
                let lining: BlockId = if below(h, 3) == 0 {
                    eco.calcite_or(p)
                } else {
                    eco.pack_ice_or(p)
                };
                c.set(x, y - 1, z, lining);
                if below(h.rotate_left(9), 16) == 0 {
                    c.set(x, y, z, eco.frost_cluster_or(p));
                }
            } else if !floor
                && c.get(x, y - 1, z) == Some(p.air)
                && roll(seed, SALT_ECOLOGY_POOL, x, y, z, 12)
            {
                c.set(x, y, z, eco.brittle_ice_or(p));
            } else if ceil && below(h.rotate_left(14), 10) == 0 {
                let len = 1 + below(h.rotate_left(22), ICICLE_MAX_LEN as u64) as i64;
                for dy in 0..len {
                    if c.get(x, y - dy, z) == Some(p.air) {
                        c.set(x, y - dy, z, eco.icicle_or(p));
                    } else {
                        break;
                    }
                }
            }
        }
    }
}
