//! 四档坡度自适应地基策略与火源免雪半径判定。
//!
//! 受控岩拱开挖、入口斜坡喉道与浅岸码头见 [`crate::carve`]。

pub use crate::carve::{build_dock, carve_entrance_throat, CarveVolume};
use crate::compile::ChunkOp;
use crate::ir::Pass;
use crate::palette::{BlockPalette, MatToken};
use mw_worldgen::biome::Biome;
use mw_worldgen::terrain::{HeightSource, SEA_LEVEL};

/// 四档坡度自适应地基策略。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FoundationPolicy {
    /// `Δh <= 1` 且陆地：贴地石质勒脚 + 门口踏步。
    SlabOnGrade,
    /// `2 <= Δh <= 4` 且陆地：低侧实心石基裙边至 `local_h - 1`，高侧阶梯挡土墙。
    RetainingTerrace,
    /// `Δh >= 5` 或水上/沼泽：四角与边梁桩基下落至河床或岩面，配横撑。
    StiltsAndPiers,
    /// 陡坡洞穴/冻原/山村：前庭出挑台，后部切入山体并以拱券岩壳衬砌。
    HillsideDugout,
}

/// 根据足迹高差 `relief`、水域千分比、生态与洞穴倾向选择地基策略。
pub fn select_foundation_policy(
    relief: i64,
    water_permille: u16,
    biome: Biome,
    allow_dugout: bool,
) -> FoundationPolicy {
    let cold_or_mountain = matches!(
        biome,
        Biome::Tundra | Biome::SnowRidge | Biome::Highland | Biome::Taiga
    );
    if allow_dugout && relief >= 5 && water_permille == 0 && cold_or_mountain {
        return FoundationPolicy::HillsideDugout;
    }
    if water_permille > 0 || matches!(biome, Biome::Wetland | Biome::Riverbank) || relief >= 5 {
        return FoundationPolicy::StiltsAndPiers;
    }
    if relief >= 2 {
        FoundationPolicy::RetainingTerrace
    } else {
        FoundationPolicy::SlabOnGrade
    }
}

/// 判断坐标 `(x, y, z)` 是否落在任一火源的 2 格免雪半径内（水平距离平方 ≤ 4 且高差 ≤ 2）。
pub fn within_heat_radius_2(pos: [i64; 3], heat_sources: &[[i64; 3]]) -> bool {
    heat_sources.iter().any(|&[hx, hy, hz]| {
        let (dx, dz, dy) = (pos[0] - hx, pos[2] - hz, (pos[1] - hy).abs());
        dx * dx + dz * dz <= 4 && dy <= 2
    })
}

/// 按给定地基策略生成覆盖水平足迹 `[min_x..=max_x, min_z..=max_z]` 的 Pass B 基座操作。
#[allow(clippy::too_many_arguments)]
pub fn build_foundation(
    policy: FoundationPolicy,
    min_xz: [i64; 2],
    max_xz: [i64; 2],
    floor_y: i64,
    biome: Biome,
    seed: i64,
    height: &dyn HeightSource,
    palette: &BlockPalette,
    heat_sources: &[[i64; 3]],
) -> Vec<ChunkOp> {
    let mut ops = Vec::new();
    let skirt = if biome == Biome::Tundra {
        palette.weather.deep_stone
    } else {
        palette.resolve(biome, MatToken::WallAccent)
    };
    let pier = if biome == Biome::Tundra {
        palette.weather.deep_stone
    } else {
        palette.resolve(biome, MatToken::Pillar)
    };
    let beam = palette.resolve(biome, MatToken::Beam);
    let (x0, x1) = (min_xz[0].min(max_xz[0]), min_xz[0].max(max_xz[0]));
    let (z0, z1) = (min_xz[1].min(max_xz[1]), min_xz[1].max(max_xz[1]));
    let mut push = |pass, x, y, z, block| {
        ops.push(ChunkOp {
            pass,
            world: [x, y, z],
            block,
        });
    };

    match policy {
        FoundationPolicy::SlabOnGrade => {
            for z in z0..=z1 {
                for x in x0..=x1 {
                    let edge = x == x0 || x == x1 || z == z0 || z == z1;
                    let local_h = height.surface(seed, x, z);
                    if edge {
                        for y in (local_h - 1).min(floor_y - 1).max(1)..floor_y {
                            push(Pass::Foundation, x, y, z, skirt);
                        }
                    } else if local_h < floor_y - 1 {
                        push(Pass::Foundation, x, floor_y - 1, z, skirt);
                    }
                }
            }
        }
        FoundationPolicy::RetainingTerrace => {
            for z in z0..=z1 {
                for x in x0..=x1 {
                    let local_h = height.surface(seed, x, z);
                    let edge = x == x0 || x == x1 || z == z0 || z == z1;
                    if local_h < floor_y {
                        for y in (local_h - 1).max(1)..floor_y {
                            if edge || y == floor_y - 1 || local_h < floor_y - 1 {
                                push(Pass::Foundation, x, y, z, skirt);
                            }
                        }
                    } else if edge && local_h > floor_y {
                        for y in (floor_y + 1)..=local_h.min(floor_y + 3) {
                            push(Pass::Foundation, x, y, z, skirt);
                        }
                    }
                }
            }
        }
        FoundationPolicy::StiltsAndPiers => {
            for z in z0..=z1 {
                for x in x0..=x1 {
                    let on_x = x == x0 || x == x1 || (x - x0).rem_euclid(4) == 0;
                    let on_z = z == z0 || z == z1 || (z - z0).rem_euclid(4) == 0;
                    let edge = x == x0 || x == x1 || z == z0 || z == z1;
                    if on_x && on_z {
                        let local_h = height.surface(seed, x, z);
                        for y in (local_h - 1).max(1)..floor_y {
                            push(Pass::Foundation, x, y, z, pier);
                        }
                        if biome == Biome::Tundra
                            && local_h <= SEA_LEVEL
                            && !within_heat_radius_2([x, floor_y + 1, z], heat_sources)
                        {
                            push(Pass::Weathering, x, floor_y + 1, z, palette.snow_layer);
                        }
                    } else if edge && floor_y > 2 {
                        push(Pass::Foundation, x, floor_y - 1, z, beam);
                    }
                }
            }
        }
        FoundationPolicy::HillsideDugout => {
            let mid_z = (z0 + z1).div_euclid(2);
            for z in z0..=z1 {
                for x in x0..=x1 {
                    let local_h = height.surface(seed, x, z);
                    if z <= mid_z {
                        if x == x0 || x == x1 || z == z0 {
                            for y in (local_h - 1).max(1)..floor_y {
                                push(Pass::Foundation, x, y, z, pier);
                            }
                        }
                    } else {
                        for y in (floor_y + 1)..(floor_y + 4) {
                            if x == x0 || x == x1 || z == z1 {
                                push(Pass::Foundation, x, y, z, skirt);
                            } else {
                                push(Pass::Excavate, x, y, z, palette.air);
                            }
                        }
                    }
                }
            }
        }
    }
    ops
}
