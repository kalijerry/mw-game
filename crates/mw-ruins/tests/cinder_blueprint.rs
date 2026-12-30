//! 炽隙要塞与堡垒遗迹（4 类构型）蓝图块表（#6261）：
//! 验证 5 种构型的包围盒约束、4 向旋转角色守恒、战利品表 ID 绑定、
//! 标志性机关/标识点覆盖、跨区块切分一致性及 64 位坐标溢出安全。

use mw_ruins::cinder_blueprint::{
    bastion_marker_block, blocks_in_chunk_xz, build_cinder_blueprint, rotate_local_xz,
    BlueprintBlock, BlueprintRole, BLUEPRINT_CHUNK_SIZE,
};
use mw_ruins::cinder_loot::{bastion_loot_table, citadel_loot_table, GOLD_BLOCK_ITEM};
use mw_ruins::cinder_sites::{
    cinder_site_bbox, cinder_site_spec, BastionLayout, CinderSiteAnchor, CinderSiteKind,
};
use mw_world::{BlockPos, Coord};
use std::collections::BTreeSet;

fn make_anchor(
    kind: CinderSiteKind,
    layout: Option<BastionLayout>,
    x: Coord,
    y: Coord,
    z: Coord,
    rotation: u8,
) -> CinderSiteAnchor {
    let spec = cinder_site_spec(kind);
    CinderSiteAnchor {
        kind,
        bastion_layout: layout,
        pos: BlockPos::new(x, y, z),
        size: spec.size,
        rotation,
        site_key: 0x4349_4e44_4552_0001,
        loot_tables: spec.loot_tables,
    }
}

fn collect_via_chunks(anchor: &CinderSiteAnchor) -> Vec<BlueprintBlock> {
    let (bmin, bmax) = cinder_site_bbox(anchor);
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

fn check_variants(
    kind: CinderSiteKind,
    layout: Option<BastionLayout>,
    expected_loot: &[&str],
    expected_markers: &[&str],
) {
    let mut base_counts = None;
    for rot in 0..4_u8 {
        let anchor = make_anchor(kind, layout, 21, 48, -33, rot);
        let (bmin, bmax) = cinder_site_bbox(&anchor);
        let blocks = build_cinder_blueprint(&anchor);
        assert!(
            !blocks.is_empty(),
            "{kind:?} {layout:?} rot={rot}: 蓝图为空"
        );

        let mut coords = BTreeSet::new();
        let mut loot_tables = BTreeSet::new();
        let mut marker_ids = BTreeSet::new();
        let (mut f, mut s, mut l, mut m) = (0usize, 0usize, 0usize, 0usize);
        let mut prev_key = None;

        for blk in &blocks {
            assert!(
                blk.x >= bmin.x
                    && blk.x <= bmax.x
                    && blk.y >= bmin.y
                    && blk.y <= bmax.y
                    && blk.z >= bmin.z
                    && blk.z <= bmax.z,
                "{kind:?} {layout:?} rot={rot}: 方块越界 {blk:?} vs {bmin:?}..={bmax:?}"
            );
            assert!(blk.block_id.starts_with("base:"));
            let key = (blk.y, blk.z, blk.x);
            if let Some(pk) = prev_key {
                assert!(
                    pk < key,
                    "{kind:?} {layout:?} rot={rot}: 未按 (y, z, x) 严格升序"
                );
            }
            prev_key = Some(key);
            assert!(coords.insert((blk.x, blk.y, blk.z)));

            match blk.role {
                BlueprintRole::Foundation => f += 1,
                BlueprintRole::Shell => s += 1,
                BlueprintRole::LootChest => {
                    l += 1;
                    let table = blk.loot_table.expect("战利品宝箱必须绑定表 ID");
                    loot_tables.insert(table);
                }
                BlueprintRole::Marker => {
                    m += 1;
                    marker_ids.insert(blk.block_id);
                }
            }
        }

        assert!(
            f > 0 && s > 0 && l > 0 && m > 0,
            "{kind:?} {layout:?} rot={rot}: 缺少角色 f={f} s={s} l={l} m={m}"
        );
        for &lt in expected_loot {
            assert!(
                loot_tables.contains(lt),
                "{kind:?} {layout:?} rot={rot}: 缺少战利品表 {lt}"
            );
        }
        for &mk in expected_markers {
            assert!(
                marker_ids.contains(mk),
                "{kind:?} {layout:?} rot={rot}: 缺少标识点 {mk}"
            );
        }

        let counts = (f, s, l, m);
        if let Some(prev) = base_counts {
            assert_eq!(
                prev, counts,
                "{kind:?} {layout:?} rot={rot}: 旋转后角色数变化"
            );
        } else {
            base_counts = Some(counts);
        }
    }
}

#[test]
fn citadel_and_all_four_bastion_layouts_satisfy_contracts() {
    check_variants(
        CinderSiteKind::Citadel,
        None,
        &[citadel_loot_table(false).id, citadel_loot_table(true).id],
        &[
            "base:cinder_citadel_marker",
            "base:ember_spawner",
            "base:cinder_wart",
        ],
    );

    for layout in BastionLayout::ALL {
        let mut markers = vec![bastion_marker_block(layout)];
        match layout {
            BastionLayout::Bridge => markers.push("base:bastion_brute_anchor"),
            BastionLayout::Stables => markers.push("base:beast_pen_anchor"),
            BastionLayout::Housing => markers.push("base:cinder_wart"),
            BastionLayout::Treasury => {
                markers.push(GOLD_BLOCK_ITEM);
                markers.push("base:magma_cube_spawner");
            }
        }
        check_variants(
            CinderSiteKind::Bastion,
            Some(layout),
            &[bastion_loot_table(layout).id],
            &markers,
        );
    }
}

#[test]
fn chunk_splitting_matches_full_blueprint_at_large_coords() {
    let base_x: Coord = 1_i64 << 37;
    let base_z: Coord = -(1_i64 << 36);
    let cases = [
        (CinderSiteKind::Citadel, None, 1_u8),
        (CinderSiteKind::Bastion, Some(BastionLayout::Bridge), 0),
        (CinderSiteKind::Bastion, Some(BastionLayout::Stables), 1),
        (CinderSiteKind::Bastion, Some(BastionLayout::Housing), 2),
        (CinderSiteKind::Bastion, Some(BastionLayout::Treasury), 3),
    ];
    for (kind, layout, rot) in cases {
        let anchor = make_anchor(kind, layout, base_x + 15, 52, base_z - 15, rot);
        let full = build_cinder_blueprint(&anchor);
        let again = build_cinder_blueprint(&anchor);
        assert_eq!(full, again, "{kind:?} {layout:?}: 重复生成结果不一致");

        let chunked = collect_via_chunks(&anchor);
        assert_eq!(
            full, chunked,
            "{kind:?} {layout:?}: 跨区块切分与整块生成不一致"
        );

        let far = blocks_in_chunk_xz(&anchor, (base_x / BLUEPRINT_CHUNK_SIZE) + 1000, 0);
        assert!(far.is_empty());
    }
}

#[test]
fn overflow_safe_chunks_and_default_bastion_layout() {
    let anchor = make_anchor(CinderSiteKind::Bastion, None, 0, 44, 0, 0);
    let blocks = build_cinder_blueprint(&anchor);
    assert!(blocks
        .iter()
        .any(|b| b.block_id == bastion_marker_block(BastionLayout::Bridge)));
    assert!(blocks_in_chunk_xz(&anchor, Coord::MIN, 0).is_empty());
    assert!(blocks_in_chunk_xz(&anchor, Coord::MAX, 0).is_empty());
    assert!(blocks_in_chunk_xz(&anchor, 0, Coord::MIN).is_empty());
    assert!(blocks_in_chunk_xz(&anchor, 0, Coord::MAX).is_empty());
    assert_eq!(rotate_local_xz(11, 7, 2, 1, 0), (2, 1));
    assert_eq!(rotate_local_xz(11, 7, 2, 1, 1), (5, 2));
    assert_eq!(rotate_local_xz(11, 7, 2, 1, 2), (8, 5));
    assert_eq!(rotate_local_xz(11, 7, 2, 1, 3), (1, 8));
}
