//! 受控岩拱开挖过渡外壳、地下入口斜坡喉道与浅岸码头栈道。

use crate::compile::ChunkOp;
use crate::foundation::within_heat_radius_2;
use crate::ir::Pass;
use crate::palette::{BlockPalette, MatToken};
use crate::plan::Dir4;
use mw_world::BlockId;
use mw_worldgen::biome::Biome;
use mw_worldgen::hash::hash3_versioned;
use mw_worldgen::terrain::{HeightSource, SEA_LEVEL};

const CARVE_VERSION: u32 = 1;
const CARVE_SALT: u32 = 0xF0DA_0001;

/// 受控岩拱开挖体积：外壳 1–2 格按坐标哈希混入本地岩层，削角成八角/拱顶。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CarveVolume {
    /// 最小角 `[x, y, z]`（含）。
    pub min: [i64; 3],
    /// 最大角 `[x, y, z]`（含）。
    pub max: [i64; 3],
    /// 混合外壳厚度（自动钳位到 `1..=2`）。
    pub blend_shell: u8,
    /// 是否削角为八角/拱顶轮廓。
    pub arch_chamfer: bool,
}

impl CarveVolume {
    /// 生成岩拱开挖与过渡外壳操作（Pass A）。
    pub fn emit(&self, seed: i64, biome: Biome, palette: &BlockPalette) -> Vec<ChunkOp> {
        let shell = i64::from(self.blend_shell.clamp(1, 2));
        let strata: [BlockId; 4] = match biome {
            Biome::RedSand | Biome::Scrub => [
                palette.weather.sandstone,
                palette.weather.sandstone,
                palette.weather.limestone,
                palette.weather.deep_stone,
            ],
            _ => [
                palette.weather.limestone,
                palette.weather.sandstone,
                palette.weather.deep_stone,
                palette.theme(biome).moss,
            ],
        };
        let mut ops = Vec::new();
        for y in (self.min[1] - shell)..=(self.max[1] + shell) {
            for z in (self.min[2] - shell)..=(self.max[2] + shell) {
                for x in (self.min[0] - shell)..=(self.max[0] + shell) {
                    let inside = x >= self.min[0]
                        && x <= self.max[0]
                        && y >= self.min[1]
                        && y <= self.max[1]
                        && z >= self.min[2]
                        && z <= self.max[2];
                    let top_corner = self.arch_chamfer
                        && y == self.max[1]
                        && (x == self.min[0]
                            || x == self.max[0]
                            || z == self.min[2]
                            || z == self.max[2]);
                    let block = if inside && !top_corner {
                        palette.air
                    } else {
                        let h = hash3_versioned(CARVE_VERSION, seed, CARVE_SALT, x, y, z);
                        strata[(h & 3) as usize]
                    };
                    ops.push(ChunkOp {
                        pass: Pass::Excavate,
                        world: [x, y, z],
                        block,
                    });
                }
            }
        }
        ops
    }
}

/// 从地下入口 `portal` 沿 `dir` 向外切出落点精确衔接 `height.surface` 的石阶喉道。
pub fn carve_entrance_throat(
    portal: [i64; 3],
    dir: Dir4,
    seed: i64,
    height: &dyn HeightSource,
    palette: &BlockPalette,
    biome: Biome,
) -> Vec<ChunkOp> {
    let (dx, dz) = match dir {
        Dir4::North => (0, -1),
        Dir4::East => (1, 0),
        Dir4::South => (0, 1),
        Dir4::West => (-1, 0),
    };
    let step_block = palette.resolve(biome, MatToken::Stair);
    let mut ops = Vec::new();
    let (mut x, mut y, mut z) = (portal[0], portal[1], portal[2]);
    for _ in 0..48 {
        x += dx;
        z += dz;
        let surf = height.surface(seed, x, z);
        if y < surf {
            y += 1;
        } else if y > surf {
            y -= 1;
        }
        ops.push(ChunkOp {
            pass: Pass::Foundation,
            world: [x, y, z],
            block: step_block,
        });
        ops.push(ChunkOp {
            pass: Pass::Excavate,
            world: [x, y + 1, z],
            block: palette.air,
        });
        ops.push(ChunkOp {
            pass: Pass::Excavate,
            world: [x, y + 2, z],
            block: palette.air,
        });
        if y == surf {
            break;
        }
    }
    ops
}

/// 浅岸码头栈道（固定在 `SEA_LEVEL + 1` 或 `+ 2`，配下水梯阶与冻原积雪）。
#[allow(clippy::too_many_arguments)]
pub fn build_dock(
    start: [i64; 2],
    dir: Dir4,
    length: i64,
    high_deck: bool,
    biome: Biome,
    seed: i64,
    height: &dyn HeightSource,
    palette: &BlockPalette,
    heat_sources: &[[i64; 3]],
) -> Vec<ChunkOp> {
    let deck_y = SEA_LEVEL + if high_deck { 2 } else { 1 };
    let (dx, dz) = match dir {
        Dir4::North => (0, -1),
        Dir4::East => (1, 0),
        Dir4::South => (0, 1),
        Dir4::West => (-1, 0),
    };
    let plank = palette.resolve(biome, MatToken::DockPlank);
    let pier = if biome == Biome::Tundra {
        palette.weather.deep_stone
    } else {
        palette.weather.log
    };
    let len = length.max(1);
    let mut ops = Vec::new();
    for i in 0..len {
        let (x, z) = (start[0] + dx * i, start[1] + dz * i);
        ops.push(ChunkOp {
            pass: Pass::Foundation,
            world: [x, deck_y, z],
            block: plank,
        });
        if i == 0 || i == len - 1 || i % 4 == 0 {
            for y in (height.surface(seed, x, z) - 1).max(1)..deck_y {
                ops.push(ChunkOp {
                    pass: Pass::Foundation,
                    world: [x, y, z],
                    block: pier,
                });
            }
            if biome == Biome::Tundra && !within_heat_radius_2([x, deck_y + 1, z], heat_sources) {
                ops.push(ChunkOp {
                    pass: Pass::Weathering,
                    world: [x, deck_y + 1, z],
                    block: palette.snow_layer,
                });
            }
        }
    }
    let (tip_x, tip_z) = (start[0] + dx * len, start[1] + dz * len);
    for y in SEA_LEVEL..=deck_y {
        ops.push(ChunkOp {
            pass: Pass::Fixtures,
            world: [tip_x, y, tip_z],
            block: palette.weather.ladder,
        });
    }
    ops
}
