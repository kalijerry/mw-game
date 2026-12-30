//! 地下与考古遗迹蓝图块表（#6260 切片 3）：
//! 四类结构完整性、4 向旋转包围盒约束、战利品表/宝库/刷怪笼/可疑沙块节点覆盖与跨区块切分一致性测试。

use mw_ruins::underground_blueprint::{
    blocks_in_chunk_xz, build_underground_blueprint, rotate_local_xz, UndergroundBlueprintBlock,
    UndergroundRole, BLUEPRINT_CHUNK_SIZE,
};
use mw_ruins::underground_sites::{
    underground_site_bbox, underground_site_spec, UndergroundSiteAnchor, UndergroundSiteKind,
};
use mw_world::{BlockPos, Coord};
use std::collections::BTreeSet;

fn make_anchor(
    kind: UndergroundSiteKind,
    x: Coord,
    y: Coord,
    z: Coord,
    rotation: u8,
) -> UndergroundSiteAnchor {
    let spec = underground_site_spec(kind);
    UndergroundSiteAnchor {
        kind,
        pos: BlockPos::new(x, y, z),
        size: spec.size,
        rotation,
        site_key: 0x0fed_cba9_8765_4321,
        loot_tables: spec.loot_tables,
    }
}

fn collect_via_chunks(anchor: &UndergroundSiteAnchor) -> Vec<UndergroundBlueprintBlock> {
    let (bmin, bmax) = underground_site_bbox(anchor);
    let cx0 = bmin.x.div_euclid(BLUEPRINT_CHUNK_SIZE);
    let cx1 = bmax.x.div_euclid(BLUEPRINT_CHUNK_SIZE);
    let cz0 = bmin.z.div_euclid(BLUEPRINT_CHUNK_SIZE);
    let cz1 = bmax.z.div_euclid(BLUEPRINT_CHUNK_SIZE);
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
fn all_four_underground_sites_satisfy_bbox_roles_and_rotation_invariance() {
    for kind in UndergroundSiteKind::ALL {
        let mut base_counts = None;
        for rot in 0..4_u8 {
            let anchor = make_anchor(kind, 17, -24, -31, rot);
            let (bmin, bmax) = underground_site_bbox(&anchor);
            let blocks = build_underground_blueprint(&anchor);
            assert!(!blocks.is_empty(), "{kind:?} rot={rot}: 蓝图为空");

            let mut coords = BTreeSet::new();
            let mut loot_tables = BTreeSet::new();
            let mut suspicious_ids = BTreeSet::new();
            let (mut f, mut s, mut sp, mut lc, mut v, mut sn, mut d) =
                (0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
            let mut prev_key = None;

            for blk in &blocks {
                assert!(
                    blk.x >= bmin.x
                        && blk.x <= bmax.x
                        && blk.y >= bmin.y
                        && blk.y <= bmax.y
                        && blk.z >= bmin.z
                        && blk.z <= bmax.z,
                    "{kind:?} rot={rot}: 方块越界 {blk:?} vs {bmin:?}..={bmax:?}"
                );
                assert!(blk.block_id.starts_with("base:"));
                let key = (blk.y, blk.z, blk.x);
                if let Some(pk) = prev_key {
                    assert!(pk < key, "{kind:?} rot={rot}: 输出未按 (y, z, x) 严格升序");
                }
                prev_key = Some(key);
                assert!(coords.insert((blk.x, blk.y, blk.z)));

                match blk.role {
                    UndergroundRole::Foundation => f += 1,
                    UndergroundRole::Shell => s += 1,
                    UndergroundRole::SpawnerAnchor => sp += 1,
                    UndergroundRole::LootChest => {
                        lc += 1;
                        if let Some(t) = blk.loot_table {
                            loot_tables.insert(t);
                        }
                    }
                    UndergroundRole::Vault => {
                        v += 1;
                        if let Some(t) = blk.loot_table {
                            loot_tables.insert(t);
                        }
                    }
                    UndergroundRole::SuspiciousNode => {
                        sn += 1;
                        suspicious_ids.insert(blk.block_id);
                    }
                    UndergroundRole::Detail => d += 1,
                }
            }

            assert!(f > 0 && s > 0, "{kind:?} rot={rot}: 缺少地基或外壳");
            for &expected in anchor.loot_tables {
                assert!(
                    loot_tables.contains(expected),
                    "{kind:?} rot={rot}: 缺少战利品表 {expected}"
                );
            }
            match kind {
                UndergroundSiteKind::Mineshaft => {
                    assert!(sp >= 1 && lc >= 2 && d >= 1);
                }
                UndergroundSiteKind::Dungeon => {
                    assert!(sp >= 1 && lc >= 2);
                }
                UndergroundSiteKind::TrialChamber => {
                    assert!(sp >= 4 && v >= 2 && lc >= 1);
                }
                UndergroundSiteKind::AncientRoadRuins => {
                    assert!(sn >= 4 && lc >= 1);
                    assert!(suspicious_ids.contains("base:suspicious_sand"));
                    assert!(suspicious_ids.contains("base:suspicious_gravel"));
                }
            }

            let counts = (f, s, sp, lc, v, sn, d);
            if let Some(prev) = base_counts {
                assert_eq!(prev, counts, "{kind:?} rot={rot}: 旋转后角色数变化");
            } else {
                base_counts = Some(counts);
            }
        }
    }
}

#[test]
fn chunk_splitting_matches_full_blueprint_at_large_coords() {
    let base_x: Coord = 1_i64 << 36;
    let base_z: Coord = -(1_i64 << 35);
    for kind in UndergroundSiteKind::ALL {
        let anchor = make_anchor(kind, base_x + 15, -32, base_z - 15, 3);
        let full = build_underground_blueprint(&anchor);
        let full_again = build_underground_blueprint(&anchor);
        assert_eq!(full, full_again, "{kind:?}: 重复生成结果不一致");

        let chunked = collect_via_chunks(&anchor);
        assert_eq!(full, chunked, "{kind:?}: 跨区块切分与整块生成不一致");

        let far = blocks_in_chunk_xz(&anchor, (base_x / BLUEPRINT_CHUNK_SIZE) + 1000, 0);
        assert!(far.is_empty());
    }
}

#[test]
fn overflow_safe_chunks_and_rotation_helper() {
    let anchor = make_anchor(UndergroundSiteKind::Dungeon, 0, -20, 0, 0);
    assert!(blocks_in_chunk_xz(&anchor, Coord::MIN, 0).is_empty());
    assert!(blocks_in_chunk_xz(&anchor, Coord::MAX, 0).is_empty());
    assert_eq!(rotate_local_xz(9, 9, 1, 2, 0), (1, 2));
    assert_eq!(rotate_local_xz(9, 9, 1, 2, 1), (6, 1));
    assert_eq!(rotate_local_xz(9, 9, 1, 2, 2), (7, 6));
    assert_eq!(rotate_local_xz(9, 9, 1, 2, 3), (2, 7));
}
