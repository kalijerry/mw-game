//! 终境浮空外岛三类结构蓝图块表（#6262）：
//! 验证折跃果林、终境城高塔与浮空帆舰的包围盒约束、4 向旋转角色守恒、
//! 战利品表 ID 绑定、关键标识点覆盖、跨区块切分一致性及 64 位坐标溢出安全。

use mw_ruins::void_blueprint::{
    blocks_in_chunk_xz, build_void_blueprint, rotate_local_xz, void_site_marker_block,
    BlueprintBlock, BlueprintRole, BLUEPRINT_CHUNK_SIZE,
};
use mw_ruins::void_loot::{SKY_SHIP_CHEST_LOOT, VOID_CITY_TOWER_LOOT, WARP_GROVE_CACHE_LOOT};
use mw_ruins::void_sites::{void_site_bbox, void_site_spec, VoidSiteAnchor, VoidSiteKind};
use mw_world::{BlockPos, Coord};
use std::collections::BTreeSet;

fn make_anchor(
    kind: VoidSiteKind,
    x: Coord,
    y: Coord,
    z: Coord,
    rotation: u8,
    tower_floors: u8,
    has_sky_ship: bool,
) -> VoidSiteAnchor {
    let spec = void_site_spec(kind);
    VoidSiteAnchor {
        kind,
        pos: BlockPos::new(x, y, z),
        size: spec.size,
        rotation,
        site_key: 0x564F_4944_0000_0001,
        tower_floors,
        has_sky_ship,
        loot_tables: spec.loot_tables,
    }
}

fn collect_via_chunks(anchor: &VoidSiteAnchor) -> Vec<BlueprintBlock> {
    let (bmin, bmax) = void_site_bbox(anchor);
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
    kind: VoidSiteKind,
    tower_floors: u8,
    has_sky_ship: bool,
    expected_loot: &[&str],
    expected_markers: &[&str],
) {
    let mut base_counts = None;
    for rot in 0..4_u8 {
        let anchor = make_anchor(kind, 1521, 64, -1233, rot, tower_floors, has_sky_ship);
        let (bmin, bmax) = void_site_bbox(&anchor);
        let blocks = build_void_blueprint(&anchor);
        assert!(
            !blocks.is_empty(),
            "{kind:?} floors={tower_floors} rot={rot}: 蓝图为空"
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
                "{kind:?} rot={rot}: 方块越界 {blk:?} vs {bmin:?}..={bmax:?}"
            );
            assert!(blk.block_id.starts_with("base:"));
            let key = (blk.y, blk.z, blk.x);
            if let Some(pk) = prev_key {
                assert!(pk < key, "{kind:?} rot={rot}: 未按 (y, z, x) 严格升序");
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
            "{kind:?} rot={rot}: 缺少角色 f={f} s={s} l={l} m={m}"
        );
        for &lt in expected_loot {
            assert!(
                loot_tables.contains(lt),
                "{kind:?} rot={rot}: 缺少战利品表 {lt}"
            );
        }
        for &mk in expected_markers {
            assert!(
                marker_ids.contains(mk),
                "{kind:?} rot={rot}: 缺少标识点 {mk}"
            );
        }

        let counts = (f, s, l, m);
        if let Some(prev) = base_counts {
            assert_eq!(prev, counts, "{kind:?} rot={rot}: 旋转后角色数变化");
        } else {
            base_counts = Some(counts);
        }
    }
}

#[test]
fn all_three_void_site_kinds_satisfy_contracts() {
    check_variants(
        VoidSiteKind::WarpGrove,
        0,
        false,
        &[WARP_GROVE_CACHE_LOOT.id],
        &[
            void_site_marker_block(VoidSiteKind::WarpGrove),
            "base:warp_fruit_node",
            "base:void_lamp",
        ],
    );

    check_variants(
        VoidSiteKind::VoidCity,
        3,
        true,
        &[VOID_CITY_TOWER_LOOT.id, SKY_SHIP_CHEST_LOOT.id],
        &[
            void_site_marker_block(VoidSiteKind::VoidCity),
            "base:void_turret_anchor",
            "base:void_dock_beacon",
        ],
    );

    check_variants(
        VoidSiteKind::VoidCity,
        1,
        false,
        &[VOID_CITY_TOWER_LOOT.id, SKY_SHIP_CHEST_LOOT.id],
        &[
            void_site_marker_block(VoidSiteKind::VoidCity),
            "base:void_turret_anchor",
        ],
    );

    check_variants(
        VoidSiteKind::SkyShip,
        0,
        true,
        &[SKY_SHIP_CHEST_LOOT.id],
        &[
            void_site_marker_block(VoidSiteKind::SkyShip),
            "base:sky_ship_helm",
            "base:warden_trophy_mount",
            "base:void_turret_anchor",
        ],
    );
}

#[test]
fn void_city_scales_with_tower_floors() {
    let low = make_anchor(VoidSiteKind::VoidCity, 1200, 62, 1200, 0, 1, false);
    let high = make_anchor(VoidSiteKind::VoidCity, 1200, 62, 1200, 0, 4, false);
    let low_blocks = build_void_blueprint(&low);
    let high_blocks = build_void_blueprint(&high);
    assert!(high_blocks.len() > low_blocks.len());
    assert!(low_blocks
        .iter()
        .all(|b| b.block_id != "base:void_dock_beacon"));
}

#[test]
fn chunk_splitting_matches_full_blueprint_at_large_coords() {
    let base_x: Coord = 1_i64 << 37;
    let base_z: Coord = -(1_i64 << 36);
    let cases = [
        (VoidSiteKind::WarpGrove, 0_u8, 0_u8, false),
        (VoidSiteKind::VoidCity, 1, 4, true),
        (VoidSiteKind::VoidCity, 2, 2, false),
        (VoidSiteKind::SkyShip, 3, 0, true),
    ];
    for (kind, rot, floors, has_ship) in cases {
        let anchor = make_anchor(kind, base_x + 15, 72, base_z - 15, rot, floors, has_ship);
        let full = build_void_blueprint(&anchor);
        let again = build_void_blueprint(&anchor);
        assert_eq!(full, again, "{kind:?}: 重复生成结果不一致");

        let chunked = collect_via_chunks(&anchor);
        assert_eq!(full, chunked, "{kind:?}: 跨区块切分与整块生成不一致");

        let far = blocks_in_chunk_xz(&anchor, (base_x / BLUEPRINT_CHUNK_SIZE) + 1000, 0);
        assert!(far.is_empty());
    }
}

#[test]
fn overflow_safe_chunks_and_rotation() {
    let anchor = make_anchor(VoidSiteKind::SkyShip, 1200, 96, -1200, 0, 0, true);
    assert!(blocks_in_chunk_xz(&anchor, Coord::MIN, 0).is_empty());
    assert!(blocks_in_chunk_xz(&anchor, Coord::MAX, 0).is_empty());
    assert!(blocks_in_chunk_xz(&anchor, 0, Coord::MIN).is_empty());
    assert!(blocks_in_chunk_xz(&anchor, 0, Coord::MAX).is_empty());
    assert_eq!(rotate_local_xz(11, 7, 2, 1, 0), (2, 1));
    assert_eq!(rotate_local_xz(11, 7, 2, 1, 1), (5, 2));
    assert_eq!(rotate_local_xz(11, 7, 2, 1, 2), (8, 5));
    assert_eq!(rotate_local_xz(11, 7, 2, 1, 3), (1, 8));
}
