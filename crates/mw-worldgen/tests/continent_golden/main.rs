//! 每个预设先核对独立数组的基准，再比对全新生成器在多种派发顺序下的每一格。
mod reference;
use mw_world::{Chunk, ChunkPos, Coord, LocalPos, Registry};
use mw_worldgen::climate::Biome;
use mw_worldgen::landscape::{self, Definition, SurfaceMode};
use mw_worldgen::{Palette, SerialDispatch, WorkDispatch, WorldGen};
use reference::Grid;

const SEED: i64 = 42;
type Sample = ([Coord; 3], u64);

struct Pool(usize);

impl WorkDispatch for Pool {
    fn for_each<T: Send>(&self, items: &mut [T], f: impl Fn(&mut T) + Sync + Send) {
        let batch = items.len().div_ceil(self.0).max(1);
        std::thread::scope(|s| {
            for group in items.chunks_mut(batch) {
                s.spawn(|| group.iter_mut().for_each(&f));
            }
        });
    }
}

fn palette() -> Palette {
    Palette::register(&mut Registry::new()).unwrap()
}

fn compare(chunk: &Chunk, expected: &Grid, pos: ChunkPos) {
    for (i, id) in expected.cells.iter().enumerate() {
        let at = LocalPos::new((i % 16) as u8, (i / 256) as u8, (i / 16 % 16) as u8);
        assert_eq!(&chunk.get(at), id, "区块 {pos:?} 格 {at:?}");
    }
}

fn verify(build: impl Fn() -> WorldGen, samples: &[Sample]) {
    let reference = build();
    let mut expected = Vec::new();
    let mut positions = Vec::new();
    for &([x, y, z], fingerprint) in samples {
        let pos = ChunkPos::new(x, y, z);
        let grid = Grid::draw(&reference, pos);
        let hash = grid.cells.iter().fold(0u64, |h, id| {
            h.wrapping_mul(1_099_511_628_211)
                .wrapping_add(u64::from(id.0) + 1)
        });
        assert_eq!(hash, fingerprint, "区块 {pos:?}，先复核历史阶段与变更原因");
        expected.push(grid);
        positions.push(pos);
    }

    let chunks = build().chunks_with(&positions, &SerialDispatch);
    assert_eq!(chunks.len(), positions.len());
    for ((chunk, grid), &pos) in chunks.iter().zip(&expected).zip(&positions) {
        compare(chunk, grid, pos);
    }
    for budget in [2, 3] {
        // 反向和错位访问，在不同线程重复生成相同区块，检查冷缓存与争用。
        let mut order: Vec<_> = (0..positions.len()).rev().collect();
        if budget == 3 {
            for i in 0..positions.len() {
                order.swap(i, (i * 13 + 5) % positions.len());
            }
        }
        order.extend_from_within(..);
        let requested: Vec<_> = order.iter().map(|&i| positions[i]).collect();
        let actual = build().chunks_with(&requested, &Pool(budget));
        assert_eq!(actual.len(), order.len());
        for (chunk, i) in actual.iter().zip(order) {
            compare(chunk, &expected[i], positions[i]);
        }
    }
}

#[test]
fn frozen_presets() {
    verify(
        || WorldGen::standard(SEED, palette()),
        &[
            ([0, 3, 0], 0x8a51_c42a_f980_6c71),
            ([-3, 3, 2], 0x7855_a037_7a60_e28f),
            ([6, 4, 0], 0xa7d5_7117_7802_7f5e),
        ],
    );
    verify(
        || WorldGen::amplified(SEED, palette()),
        &[
            ([-3, 3, 2], 0xdfff_4324_8277_fab2),
            ([6, 8, 0], 0x33dd_124d_2b29_1150),
        ],
    );
    verify(
        || WorldGen::large_biomes(SEED, palette()),
        &[
            ([0, 3, 0], 0x8a51_c42a_f980_6c71),
            ([6, 4, 0], 0xb8c9_d880_72d3_6707),
        ],
    );
    verify(
        || WorldGen::single_biome(SEED, palette(), Biome::Taiga),
        &[
            ([0, 3, 0], 0xfa25_7240_c820_5a33),
            ([6, 4, 0], 0x88cf_2c8b_3c01_aacb),
        ],
    );
    verify(
        || WorldGen::skyblock(SEED, palette()),
        &[
            ([-1, 4, -1], 0x6074_63e3_0188_6ae9),
            ([0, 4, 0], 0x5e4f_d64f_2f62_ff55),
        ],
    );
    verify(
        || WorldGen::flat(SEED, palette()),
        &[([0, 4, 0], 0x51cc_e82b_ff2b_1600)],
    );
}

#[test]
fn frozen_ranges() {
    let mut def = Definition::decode(include_bytes!("legacy.json")).unwrap();
    assert_eq!((def.hydrology_version, def.ecology_version), (0, 0));
    assert_eq!(def.surface_mode, SurfaceMode::Classic);
    assert!(!def.settlements);
    verify(
        || WorldGen::mountains(SEED, palette(), &def).unwrap(),
        &[
            ([0, 4, 0], 0x7e7b_ad35_2c93_5781),
            ([74, 42, 60], 0x823a_0bce_295f_6d05),
            ([-440, 58, -39], 0xf913_9745_b7aa_9ddb),
            ([86, 16, 20], 0x3892_d3eb_11cc_24ce),
            ([-356, 37, -18], 0xb3b5_0f81_6917_8c9b),
            ([2, 3, 2], 0x3647_4fbb_9fa1_0dd6),
            ([5, 5, -522], 0x1b16_2d35_941f_71dc),
        ],
    );
    def.coast_warp = 0;
    verify(
        || WorldGen::mountains(SEED, palette(), &def).unwrap(),
        &[
            ([0, 4, 0], 0x17a0_acbd_f14e_5bfd),
            ([78, 42, 17], 0xbae6_6f1f_9c4e_5abb),
            ([-425, 58, 28], 0xba49_70b9_6a9a_dc97),
            ([73, 16, -32], 0x1bfd_26f8_0d86_6ddf),
            ([-324, 37, 68], 0x97b9_6c02_226d_cc0b),
        ],
    );
}

#[test]
fn new_worlds() {
    let mut catalog = landscape::Catalog::default();
    catalog
        .load("ranges", &Default::default(), landscape::builtin_files())
        .unwrap();
    let presets = catalog.into_definitions();
    let preset = |id: &str, mode| {
        let def = presets.iter().find(|d| d.id == id).expect("内置山海预设");
        assert_eq!(def.surface_mode, mode);
        assert_eq!(def.hydrology_version, 1);
        assert_eq!(def.ecology_version, u8::from(mode != SurfaceMode::Basic));
        assert_eq!(def.settlements, mode != SurfaceMode::Basic);
        def
    };
    let build = |d: &Definition| {
        let mut registry = Registry::new();
        let p = Palette::register(&mut registry)
            .unwrap()
            .with_loose_layers(&mut registry)
            .unwrap();
        WorldGen::mountains(SEED, p, d).unwrap()
    };
    // 树根 (-63,-122)、雪脊、河床、湖冰和海岸。宿主聚落阶段单独验证。
    let def = preset(landscape::BUILTIN_ID, SurfaceMode::Classic);
    verify(
        || build(def),
        &[
            ([0, 4, 0], 0x5814_ac62_56db_c54c),
            ([-4, 5, -8], 0x5ddf_3779_70c7_607a),
            ([74, 42, 60], 0xfd94_16c0_d613_5625),
            ([-440, 58, -39], 0xf913_9745_b7aa_9ddb),
            ([86, 16, 20], 0xa9ea_433a_dfb2_f318),
            ([-356, 37, -18], 0x86d8_8c40_841c_26d8),
            ([2, 3, 2], 0x3647_4fbb_9fa1_0dd6),
            ([5, 5, -522], 0x17a9_f5d4_fcba_102e),
            ([-295, 11, -214], 0x69c4_411e_1d9c_11df),
        ],
    );
    let def = preset("ranges:presets/grand_smooth", SurfaceMode::Smooth);
    // 林下 24 片松散草土，跨两个区块边界的起伏，以及保持完整的河床。
    verify(
        || build(def),
        &[
            ([-4, 5, -8], 0xd493_1268_777f_f080),
            ([0, 4, 0], 0xa2bf_8363_997a_b074),
            ([-1, 4, 0], 0x0617_d567_6f7d_11fd),
            ([0, 4, -1], 0x9e77_7a63_8819_5464),
            ([86, 16, 20], 0xa9ea_433a_dfb2_f318),
        ],
    );
    let def = preset("ranges:presets/grand_basic", SurfaceMode::Basic);
    verify(
        || build(def),
        &[
            ([0, 4, 0], 0xe26c_9463_9106_c205),
            ([74, 42, 60], 0x9c88_bf51_b4cb_0294),
            ([86, 16, 20], 0xe0db_cb20_9ce1_1e4c),
            ([-356, 37, -18], 0xd417_56bb_c5a6_3352),
        ],
    );
}
