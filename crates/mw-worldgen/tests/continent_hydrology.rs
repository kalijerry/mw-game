//! 每格检查真实湖床、补水掩码、实体邻岸与噪声，避免粗步长跳过窄岸和转弯处。
use mw_world::{Coord, Registry};
use mw_worldgen::{landscape, Palette, WorldGen};

const STEPS: [(Coord, Coord); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

#[derive(Default)]
struct Counts {
    shore: usize,
    lake: usize,
    river: usize,
    cut: usize,
    near: usize,
    middle: usize,
    inland: usize,
}

fn scan(seed: i64, small: bool, x0: Coord, z0: Coord, side: Coord) -> Counts {
    let mut def = landscape::builtin();
    if small {
        def.coast_warp = 0;
        for r in &mut def.recipes {
            r.size = 1024;
        }
    }
    let palette = Palette::register(&mut Registry::new()).unwrap();
    let world = WorldGen::mountains(seed, palette, &def).unwrap();
    let atlas = world.height.mountains().unwrap().atlas();
    let mut seen = Counts::default();
    for z in z0..z0 + side {
        for x in x0..x0 + side {
            let c = atlas.column(x, z);
            let p = atlas.probe(x, z);
            assert!(c.bed <= p.raw_bed, "种子 {seed} ({x},{z}) 河槽抬高了地面");
            let grain = p.raw_bed.abs_diff(p.smooth_bed);
            let full = p.detail.unsigned_abs();
            assert!(grain <= full, "种子 {seed} ({x},{z}) 噪声放大");
            if full > 0 {
                if c.lake || p.smooth_bed <= def.sea + 2 {
                    assert_eq!(grain, 0, "种子 {seed} ({x},{z}) 水际有噪点");
                    seen.near += 1;
                }
                // 从岸线向内陆，必须同时存在平滑过渡和保留完整细节的样本。
                if c.water.is_none() && grain > 0 {
                    if grain < full && (c.floodway || p.smooth_bed <= def.sea + 12) {
                        seen.middle += 1;
                    }
                    if grain == full && !c.floodway {
                        seen.inland += 1;
                    }
                }
            }
            if c.river {
                seen.river += 1;
                let level = c.water.expect("河道有水");
                assert!(c.bed < level && c.floodway);
                if level > p.channel.expect("河格处于河槽范围") {
                    // 整格补齐的对角转弯取相邻两股水面中的较低者。
                    let wet = STEPS
                        .iter()
                        .filter(|(dx, dz)| {
                            let n = atlas.column(x + dx, z + dz);
                            n.river && n.water >= Some(level)
                        })
                        .count();
                    assert!(wet >= 2, "种子 {seed} ({x},{z}) 弯道水面悬空");
                }
                seen.cut += usize::from(c.bed < p.raw_bed);
                assert!(
                    STEPS
                        .iter()
                        .any(|(dx, dz)| atlas.column(x + dx, z + dz).water.is_some()),
                    "种子 {seed} ({x},{z}) 孤立河格"
                );
            }
            if !c.lake {
                continue;
            }
            seen.lake += 1;
            let level = c.water.expect("湖盆有水");
            assert_eq!(p.lake_level, Some(level));
            assert!(
                p.mask_bed >= level && p.smooth_bed < level && c.bed <= p.smooth_bed,
                "种子 {seed} ({x},{z}) 湖底和水面掩码不一致"
            );
            for (dx, dz) in STEPS {
                let n = atlas.column(x + dx, z + dz);
                match n.water {
                    None => {
                        seen.shore += 1;
                        assert!(n.bed >= level, "种子 {seed} ({x},{z}) 向 ({dx},{dz}) 漏湖");
                    }
                    Some(y) => assert!(
                        y + 1 >= level,
                        "种子 {seed} ({x},{z}) 向 ({dx},{dz}) 出现水帘"
                    ),
                }
            }
        }
    }
    seen
}

#[test]
fn lakes_have_solid_banks_and_rivers_only_cut() {
    // 1024 直径的完整流域，另取两个溢流口窗口与默认扭曲海岸的河道弯折。
    for (seed, small, x, z, side) in [
        (-12345, true, -204, -512, 1024),
        (1, true, 120, -166, 256),
        (i64::MAX, true, 8, -138, 256),
        (-12345, false, -6496, 400, 512),
    ] {
        let s = scan(seed, small, x, z, side);
        assert!(
            s.lake > 50 && s.shore > 10 && s.river > 50 && s.cut > 10,
            "种子 {seed} 应覆盖实际河湖、下切和干岸"
        );
        assert!(
            s.near > 10 && s.middle > 10 && s.inland > 10,
            "种子 {seed} 缺少近水或陆地噪声对照"
        );
    }
}
