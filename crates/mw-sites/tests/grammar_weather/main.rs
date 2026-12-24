//! 参数化几何完备性、风化确定性、`late_terrain` 叠加与安全兜底测试。

use mw_sites::{
    apply_safety_to_chunk, arch_curve_y, arch_height, rasterize_piece, ring_points,
    spiral_stair_steps, weather_ops, AgeProfile, Axis2, BlockPalette, ChunkOp, Dir4, ExclusionSet,
    LateCavePalette, MatToken, Pass, Piece, Rect2, RoofStyle, ShapeGrammar, SiteStage, WeatherCtx,
};
use mw_world::{BlockDef, BlockId, BlockRegistry, ChunkPos, Coord, Registry};
use mw_worldgen::biome::Biome;
use mw_worldgen::hash::hash2;
use mw_worldgen::{digest, ChunkAccess, Palette, Slab, WorldGen};
use std::collections::{BTreeMap, BTreeSet};
mod weathering_determinism_protection_and_late_terrain_overlay_ops;

fn make_palette() -> (Registry, BlockPalette) {
    let mut reg = Registry::new();
    let base = Palette::register(&mut reg).unwrap();
    let bp = BlockPalette::from_lookup(&base, |n| reg.lookup(n));
    (reg, bp)
}

#[test]
fn cantilever_arch_ring_spiral_stair_and_roofs_are_complete() {
    let mut g = ShapeGrammar::new(Rect2::new(-2, -2, 2, 2), 4);
    g.extrude_y(4, MatToken::WallPrimary, MatToken::Trim)
        .cantilever(Dir4::East, 4, 4, MatToken::Floor, MatToken::Beam)
        .inset(1, 1)
        .flare(1, 1)
        .buttress(2, 3, 2, MatToken::WallAccent)
        .roof(RoofStyle::Battlement, MatToken::Roof);
    let pieces = g.finish();
    let mut solid = BTreeSet::new();
    for p in &pieces {
        if let Piece::Cuboid { min, max, .. } = *p {
            for y in min[1]..=max[1] {
                for z in min[2]..=max[2] {
                    for x in min[0]..=max[0] {
                        solid.insert([x, y, z]);
                    }
                }
            }
        }
    }
    for x in 3..=6 {
        let supported = solid.contains(&[x, 7, 0]) || solid.contains(&[x - 1, 8, 0]);
        assert!(supported, "悬臂块 ({x}, 8, 0) 缺乏支撑");
    }
    for s in 1..=3 {
        assert!(
            solid.contains(&[2 + (4 - s), 8 - s, 0]),
            "缺少牛腿托架 s={s}"
        );
    }

    for span in [7i64, 8, 12, 13] {
        for i in 0..span {
            assert_eq!(
                arch_curve_y(i, span, 6),
                arch_curve_y(span - 1 - i, span, 6)
            );
        }
    }
    assert_eq!(arch_height(0, i64::MAX / 2, 100), 100);
    assert_eq!(arch_height(1i64 << 60, 1i64 << 61, 100), 75);
    assert_eq!(arch_height(i64::MAX / 4, i64::MAX / 2, 100), 76);
    assert_eq!(arch_height(i64::MAX / 2, i64::MAX / 2, 100), 0);

    for oct in [false, true] {
        let pts: BTreeSet<[i16; 2]> = ring_points(5, 2, oct).into_iter().collect();
        assert!(!pts.is_empty());
        for &[dx, dz] in &pts {
            assert!(pts.contains(&[-dx, dz]) && pts.contains(&[dx, -dz]));
        }
    }
    // 薄壁圆环 thickness=1 在 r=2..=6 下必须连续闭合（>= 8 点且无对角断口）。
    for r in 2i16..=6 {
        let pts: BTreeSet<[i16; 2]> = ring_points(r, 1, false).into_iter().collect();
        assert!(pts.len() >= 8, "r={r} 圆环退化为 {} 点", pts.len());
        for &[dx, dz] in &pts {
            let has_nbr = (-1..=1).any(|ox| {
                (-1..=1).any(|oz| (ox != 0 || oz != 0) && pts.contains(&[dx + ox, dz + oz]))
            });
            assert!(has_nbr, "r={r} 圆环点 ({dx},{dz}) 孤立");
        }
    }
    assert_eq!(ring_points(0, 1, false), vec![[0, 0]]);

    // Dome 顶点 (0, by + r, 0) 必须实心封口，无顶洞。
    let (_, bp) = make_palette();
    let mut dg = ShapeGrammar::new(Rect2::new(-3, -3, 3, 3), 5);
    dg.roof(RoofStyle::Dome, MatToken::Roof);
    let mut dome_ops = Vec::new();
    for p in dg.finish() {
        rasterize_piece([0, 60, 0], Biome::Meadow, &p, &bp, &mut dome_ops);
    }
    assert!(
        dome_ops.iter().any(|o| o.world == [0, 68, 0]),
        "Dome 顶点 (0, 68, 0) 缺失封口"
    );

    let steps = spiral_stair_steps([0, 2, 0], 1, 3, 18);
    let mut by_y: BTreeMap<i16, Vec<[i16; 2]>> = BTreeMap::new();
    for [x, y, z] in steps {
        by_y.entry(y).or_default().push([x, z]);
    }
    assert_eq!(by_y.len(), 17);
    for y in 2..18 {
        let (a, b) = (by_y[&y][0], by_y[&(y + 1)][0]);
        assert_eq!((a[0] - b[0]).abs() + (a[1] - b[1]).abs(), 1);
    }

    for style in [
        RoofStyle::Pitched(Axis2::X),
        RoofStyle::Hip,
        RoofStyle::Dome,
        RoofStyle::Battlement,
        RoofStyle::Fractured(42),
    ] {
        let mut rg = ShapeGrammar::new(Rect2::new(-3, -3, 3, 3), 5);
        rg.roof(style, MatToken::Roof);
        assert!(!rg.finish().is_empty());
    }
}
