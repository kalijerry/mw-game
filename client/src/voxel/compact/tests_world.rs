//! Seeded `mw-world` fixture builder shared by [`CompactVertex`] round-trip tests.

use mw_world::{
    Aabb, BlockDef, BlockFinish, BlockId, BlockPos, Chunk, ChunkPos, LocalPos, PartBox, PartsShape,
    Petals, Registry, Shape, Tilt, World, AIR, CHUNK_VOLUME,
};
use std::sync::Arc;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        self.0
    }

    fn below(&mut self, limit: u64) -> u64 {
        self.next() % limit
    }
}

pub(super) struct Ids {
    pub stone: BlockId,
    pub grass: BlockId,
    pub leaves: BlockId,
    pub flower: BlockId,
    pub water: BlockId,
    pub torch: BlockId,
    pub post: BlockId,
}

pub(super) fn registry() -> (Registry, Ids) {
    let mut r = Registry::new();
    let stone = r.register(BlockDef::solid("base:stone", 1)).unwrap();
    let grass = r
        .register(BlockDef {
            textures: [2, 2, 3, 4, 2, 2],
            ..BlockDef::solid("base:grass", 2)
        })
        .unwrap();
    let leaves = r
        .register(BlockDef {
            opaque: false,
            finish: BlockFinish {
                bushy: Some(50),
                ..BlockFinish::default()
            },
            ..BlockDef::solid("base:leaves", 5)
        })
        .unwrap();
    let flower = r
        .register(BlockDef {
            solid: false,
            opaque: false,
            waving: true,
            shape: Shape::Cross(Aabb {
                min: [6, 0, 6],
                max: [26, 26, 26],
            }),
            finish: BlockFinish {
                petals: Some(Petals {
                    texture: 60,
                    cell: 3,
                    height: 11,
                }),
                ..BlockFinish::default()
            },
            ..BlockDef::solid("base:flower", 6)
        })
        .unwrap();
    let water = r
        .register(BlockDef {
            solid: false,
            opaque: false,
            liquid: true,
            translucent: true,
            ..BlockDef::solid("base:water", 7)
        })
        .unwrap();
    let tilt = Tilt {
        dir: 1,
        deg: 22,
        pivot: [16, 0, 16],
        shift: [0, 0, 0],
    };
    let stick = PartBox {
        aabb: Aabb {
            min: [14, 0, 14],
            max: [18, 20, 18],
        },
        textures: [8; 6],
        tilt,
        glow: false,
        flame: false,
    };
    let flame = PartBox {
        aabb: Aabb {
            min: [14, 20, 14],
            max: [18, 26, 18],
        },
        textures: [9; 6],
        tilt,
        glow: true,
        flame: true,
    };
    let torch = r
        .register(BlockDef {
            solid: false,
            opaque: false,
            emission: 14,
            shape: Shape::Parts(Arc::new(PartsShape::new(vec![stick, flame], None).unwrap())),
            ..BlockDef::solid("base:torch", 8)
        })
        .unwrap();
    let post_box = PartBox {
        aabb: Aabb {
            min: [11, 0, 11],
            max: [21, 32, 21],
        },
        textures: [10; 6],
        tilt: Tilt::NONE,
        glow: false,
        flame: false,
    };
    let post = r
        .register(BlockDef {
            opaque: false,
            shape: Shape::Parts(Arc::new(PartsShape::new(vec![post_box], None).unwrap())),
            ..BlockDef::solid("base:post", 10)
        })
        .unwrap();
    (
        r,
        Ids {
            stone,
            grass,
            leaves,
            flower,
            water,
            torch,
            post,
        },
    )
}

pub(super) fn seeded_world(seed: u64, ids: &Ids) -> (World, Vec<ChunkPos>) {
    let mut w = World::new();
    let mut rng = Rng(seed);
    let mut chunks = Vec::new();
    for cz in 0..2_i64 {
        for cx in 0..2_i64 {
            let pos = ChunkPos::new(cx, 0, cz);
            w.insert_chunk(pos, Chunk::filled(AIR));
            let mut light = Box::new([0u8; CHUNK_VOLUME]);
            for ly in 0..16 {
                for lz in 0..16 {
                    for lx in 0..16 {
                        let sky = 15u8;
                        let block = rng.below(16) as u8;
                        light[LocalPos::new(lx, ly, lz).index()] = (sky << 4) | block;
                    }
                }
            }
            w.set_light_chunk(pos, light);
            chunks.push(pos);
        }
    }
    for wz in 0..32_i64 {
        for wx in 0..32_i64 {
            let h = 4 + (rng.below(4) as i64) + i64::from(wx == 15 || wx == 16);
            for wy in 0..h {
                let id = if wy + 1 == h { ids.grass } else { ids.stone };
                w.set_block(BlockPos::new(wx, wy, wz), id);
            }
            if wz >= 20 && (10..22).contains(&wx) && h <= 6 {
                w.set_block(BlockPos::new(wx, h, wz), ids.water);
            } else if rng.below(10) == 0 {
                w.set_block(BlockPos::new(wx, h, wz), ids.flower);
            } else if rng.below(18) == 0 {
                w.set_block(BlockPos::new(wx, h, wz), ids.torch);
            } else if rng.below(16) == 0 {
                w.set_block(BlockPos::new(wx, h, wz), ids.post);
            }
        }
    }
    // Place bushy trees straddling chunk seams at x=16 and z=16.
    for (tx, tz) in [(15_i64, 8_i64), (16, 15), (7, 16)] {
        let base = 8 + (rng.below(3) as i64);
        for dy in 0..3_i64 {
            for dz in -1..=1_i64 {
                for dx in -1..=1_i64 {
                    w.set_block(BlockPos::new(tx + dx, base + dy, tz + dz), ids.leaves);
                }
            }
        }
    }
    (w, chunks)
}
