//! 地表与海洋探索结构蓝图块表（#6259 切片 2）：
//! 12 类结构完整性、4 向旋转包围盒约束、战利品表覆盖、露营地主题映射与跨区块切分一致性测试。

use mw_ruins::surface_blueprint::{
    blocks_in_chunk_xz, build_surface_blueprint, rotate_local_xz, BlueprintBlock, BlueprintRole,
    BLUEPRINT_CHUNK_SIZE,
};
use mw_ruins::{
    surface_site_bbox, surface_site_spec, CampTheme, SurfaceSiteAnchor, SurfaceStructureKind,
};
use mw_world::Coord;
use std::collections::BTreeSet;

fn make_anchor(
    kind: SurfaceStructureKind,
    x: Coord,
    y: Coord,
    z: Coord,
    rotation: u8,
    camp_theme: Option<CampTheme>,
) -> SurfaceSiteAnchor {
    let spec = surface_site_spec(kind);
    SurfaceSiteAnchor {
        kind,
        x,
        y,
        z,
        size: spec.size,
        depth_below_ground: spec.depth_below_ground,
        rotation,
        site_key: 0x1234_5678_9abc_def0,
        camp_theme,
        loot_tables: spec.loot_tables,
    }
}

fn collect_via_chunks(anchor: &SurfaceSiteAnchor) -> Vec<BlueprintBlock> {
    let (bmin, bmax) = surface_site_bbox(anchor);
    let cx0 = bmin[0].div_euclid(BLUEPRINT_CHUNK_SIZE);
    let cx1 = bmax[0].div_euclid(BLUEPRINT_CHUNK_SIZE);
    let cz0 = bmin[2].div_euclid(BLUEPRINT_CHUNK_SIZE);
    let cz1 = bmax[2].div_euclid(BLUEPRINT_CHUNK_SIZE);
    let mut got = Vec::new();
    for cz in cz0..=cz1 {
        for cx in cx0..=cx1 {
            got.extend(blocks_in_chunk_xz(anchor, cx, cz));
        }
    }
    got.sort_by_key(|b| (b.y, b.z, b.x));
    got
}

#[test]
fn all_twelve_structures_have_roles_loot_and_bbox_containment() {
    for kind in SurfaceStructureKind::ALL {
        let theme = if kind == SurfaceStructureKind::AbandonedCamp {
            Some(CampTheme::Forest)
        } else {
            None
        };
        let mut base_counts = None;
        for rot in 0..4_u8 {
            let anchor = make_anchor(kind, 13, 72, -19, rot, theme);
            let (bmin, bmax) = surface_site_bbox(&anchor);
            let blocks = build_surface_blueprint(&anchor);
            assert!(!blocks.is_empty(), "{kind:?} rot={rot}: 蓝图为空");

            let mut coords = BTreeSet::new();
            let mut loot_tables = BTreeSet::new();
            let (mut f, mut s, mut l, mut m) = (0usize, 0usize, 0usize, 0usize);
            for blk in &blocks {
                assert!(
                    blk.x >= bmin[0]
                        && blk.x <= bmax[0]
                        && blk.y >= bmin[1]
                        && blk.y <= bmax[1]
                        && blk.z >= bmin[2]
                        && blk.z <= bmax[2],
                    "{kind:?} rot={rot}: 方块越界 {blk:?} vs {bmin:?}..={bmax:?}"
                );
                assert!(blk.block_id.starts_with("base:"));
                assert!(
                    coords.insert((blk.x, blk.y, blk.z)),
                    "{kind:?} rot={rot}: 坐标重复"
                );
                match blk.role {
                    BlueprintRole::Foundation => f += 1,
                    BlueprintRole::Shell => s += 1,
                    BlueprintRole::LootChest => {
                        l += 1;
                        if let Some(t) = blk.loot_table {
                            loot_tables.insert(t);
                        }
                    }
                    BlueprintRole::Marker => m += 1,
                }
            }
            assert!(
                f > 0 && s > 0 && l > 0 && m > 0,
                "{kind:?} rot={rot}: 缺少角色 f={f} s={s} l={l} m={m}"
            );
            for &expected in anchor.loot_tables {
                assert!(
                    loot_tables.contains(expected),
                    "{kind:?} rot={rot}: 缺少战利品表 {expected}"
                );
            }
            if let Some(prev) = base_counts {
                assert_eq!(prev, (f, s, l, m), "{kind:?} rot={rot}: 旋转后角色数变化");
            } else {
                base_counts = Some((f, s, l, m));
            }
        }
    }
}

#[test]
fn chunk_splitting_matches_full_blueprint_at_large_coords() {
    let base_x: Coord = 1_i64 << 36;
    let base_z: Coord = -(1_i64 << 35);
    for kind in SurfaceStructureKind::ALL {
        let theme = if kind == SurfaceStructureKind::AbandonedCamp {
            Some(CampTheme::Boreal)
        } else {
            None
        };
        let anchor = make_anchor(kind, base_x + 15, 68, base_z - 15, 1, theme);
        let full = build_surface_blueprint(&anchor);
        let chunked = collect_via_chunks(&anchor);
        assert_eq!(full, chunked, "{kind:?}: 跨区块切分与整块生成不一致");

        // 远离包围盒的区块应返回空集。
        let far = blocks_in_chunk_xz(&anchor, (base_x / BLUEPRINT_CHUNK_SIZE) + 1000, 0);
        assert!(far.is_empty());
    }
}

#[test]
fn camp_blueprint_uses_all_theme_palettes_and_overflow_safe_chunks() {
    for theme in [
        CampTheme::Steppe,
        CampTheme::Forest,
        CampTheme::Boreal,
        CampTheme::Autumn,
    ] {
        let p = theme.palette();
        let anchor = make_anchor(
            SurfaceStructureKind::AbandonedCamp,
            0,
            70,
            0,
            0,
            Some(theme),
        );
        let ids: BTreeSet<&str> = build_surface_blueprint(&anchor)
            .into_iter()
            .map(|b| b.block_id)
            .collect();
        assert!(ids.contains(p.hearth));
        assert!(ids.contains(p.seat));
        assert!(ids.contains(p.bedding));
        assert!(ids.contains(p.ground_patch));
    }

    let anchor = make_anchor(SurfaceStructureKind::DesertWell, 0, 70, 0, 0, None);
    assert!(blocks_in_chunk_xz(&anchor, Coord::MIN, 0).is_empty());
    assert!(blocks_in_chunk_xz(&anchor, Coord::MAX, 0).is_empty());
    assert_eq!(rotate_local_xz(5, 7, 1, 2, 0), (1, 2));
    assert_eq!(rotate_local_xz(5, 7, 1, 2, 2), (3, 4));
    assert_eq!(rotate_local_xz(5, 7, 1, 2, 1), (4, 1));
    assert_eq!(rotate_local_xz(5, 7, 1, 2, 3), (2, 3));
}
