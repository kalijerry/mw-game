//! 两种谐振矿在桌面档里的生成参数和跨区块矿团。方块编号随内容增减变化，按名字查。

use mw_mod_worldext::{Generators, EXTENDED, LEGACY};
use mw_world::{BlockId, BlockPos, BlockRegistry, Registry};
use mw_worldgen::rare_ore::RareOre;

const SEED: i64 = -173;
const NORMAL: &str = "base:vault_ore_resonite";
const CHARGED: &str = "base:vault_ore_resonite_charged";

fn desktop() -> (Generators, BlockId, BlockId) {
    let gen = Generators::for_host(SEED, Some(""), &[]).unwrap();
    let normal = gen.blocks().lookup(NORMAL).unwrap();
    let charged = gen.blocks().lookup(CHARGED).unwrap();
    (gen, normal, charged)
}

#[test]
fn desktop_registers_both_ores_with_their_parameters() {
    assert!(mw_vault::vault_ores(&Registry::new()).is_err());
    let (gen, normal, charged) = desktop();
    let world = gen.region(LEGACY, "home").unwrap();
    assert_eq!(
        world.palette.rare,
        [
            RareOre {
                block: normal,
                y_min: 8,
                y_max: 44,
                permille: 90,
                radius: 2,
            },
            RareOre {
                block: charged,
                y_min: 4,
                y_max: 22,
                permille: 25,
                radius: 2,
            },
        ]
    );
}

#[test]
fn a_cluster_crosses_the_chunk_seam() {
    let (gen, normal, charged) = desktop();
    for (seam, ore) in [
        (BlockPos::new(-337, 11, 38), normal),
        (BlockPos::new(111, 11, 247), charged),
    ] {
        let other = seam.offset([1, 0, 0]);
        assert_ne!(seam.chunk(), other.chunk());
        for point in [seam, other] {
            let chunk = gen
                .load_or_generate(LEGACY, "home", point.chunk(), None)
                .unwrap();
            assert_eq!(chunk.get(point.local()), ore, "{point:?}");
        }
    }
}

#[test]
fn extended_host_registers_the_ores_but_does_not_scatter_them() {
    let gen = Generators::for_host(SEED, None, &[]).unwrap();
    assert!(gen.blocks().lookup(NORMAL).is_some());
    assert!(gen.blocks().lookup(CHARGED).is_some());
    for version in [LEGACY, EXTENDED] {
        assert!(gen.region(version, "home").unwrap().palette.rare.is_empty());
    }
}
