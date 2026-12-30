//! 跨蓝图统一契约验收测试（地表、地下、炽隙、终境四大确定性体素蓝图模块）。
//! 校验全构型 4 向旋转下的非空、坐标唯一、包围盒落点、16×16 区块切分一致性、
//! 大坐标防溢出确定性以及战利品表 ID 引用完整性。

use mw_ruins::cinder_blueprint::{blocks_in_chunk_xz as cinder_chunk, build_cinder_blueprint};
use mw_ruins::cinder_loot::{validate_cinder_tables, ALL_CINDER_LOOT_TABLES};
use mw_ruins::cinder_sites::{
    cinder_site_bbox, cinder_site_spec, BastionLayout, CinderSiteAnchor, CinderSiteKind,
};
use mw_ruins::surface_blueprint::{
    blocks_in_chunk_xz as surface_chunk, build_surface_blueprint, BlueprintBlock, BlueprintRole,
    BLUEPRINT_CHUNK_SIZE,
};
use mw_ruins::underground_blueprint::{
    blocks_in_chunk_xz as ug_chunk, build_underground_blueprint, UndergroundBlueprintBlock,
    UndergroundRole,
};
use mw_ruins::underground_loot::{
    validate_underground_tables, ANCIENT_ROAD_LOOT, DUNGEON_LOOT, MINESHAFT_LOOT,
    TRIAL_VAULT_OMINOUS_LOOT, TRIAL_VAULT_STANDARD_LOOT,
};
use mw_ruins::underground_sites::{
    underground_site_bbox, underground_site_spec, UndergroundSiteAnchor, UndergroundSiteKind,
};
use mw_ruins::void_blueprint::{blocks_in_chunk_xz as void_chunk, build_void_blueprint};
use mw_ruins::void_loot::{validate_void_tables, ALL_VOID_LOOT_TABLES};
use mw_ruins::void_sites::{void_site_bbox, void_site_spec, VoidSiteAnchor, VoidSiteKind};
use mw_ruins::{
    surface_site_bbox, surface_site_spec, CampTheme, SurfaceSiteAnchor, SurfaceStructureKind,
};
use mw_world::{BlockPos, Coord};
use std::collections::BTreeSet;

const LARGE_ORIGINS: [(Coord, Coord, Coord); 2] = [
    (1_i64 << 36, 64, -(1_i64 << 35)),
    (-(1_i64 << 35), 48, 1_i64 << 36),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Norm {
    pos: [Coord; 3],
    loot: bool,
    table: Option<&'static str>,
}

fn n_std(b: BlueprintBlock) -> Norm {
    let loot = b.role == BlueprintRole::LootChest;
    Norm {
        pos: [b.x, b.y, b.z],
        loot,
        table: b.loot_table,
    }
}

fn n_ug(b: UndergroundBlueprintBlock) -> Norm {
    let loot = matches!(b.role, UndergroundRole::LootChest | UndergroundRole::Vault);
    Norm {
        pos: [b.x, b.y, b.z],
        loot,
        table: b.loot_table,
    }
}

fn check(
    label: &str,
    full: &[Norm],
    again: &[Norm],
    min: [Coord; 3],
    max: [Coord; 3],
    mut chunk_fn: impl FnMut(Coord, Coord) -> Vec<Norm>,
    allowed: &BTreeSet<&str>,
) {
    assert_eq!(full, again, "{label}: 两次生成结果不一致");
    assert!(!full.is_empty(), "{label}: 蓝图为空");
    let mut coords = BTreeSet::new();
    let (mut prev, mut chests) = (None, 0usize);
    for b in full {
        let [x, y, z] = b.pos;
        assert!(
            (min[0]..=max[0]).contains(&x)
                && (min[1]..=max[1]).contains(&y)
                && (min[2]..=max[2]).contains(&z),
            "{label}: 越界 {pos:?} vs {min:?}..={max:?}",
            pos = b.pos
        );
        let key = (y, z, x);
        assert!(coords.insert(key), "{label}: 重复坐标 {key:?}");
        assert!(prev.is_none_or(|p| p < key), "{label}: 未按 (y,z,x) 升序");
        prev = Some(key);
        if b.loot {
            chests += 1;
            let id = b.table.unwrap_or_else(|| panic!("{label}: 缺战利品表 ID"));
            assert!(
                !id.is_empty() && allowed.contains(id),
                "{label}: 非法战利品表 `{id}`"
            );
        }
    }
    assert!(chests > 0, "{label}: 缺少战利品槽位");
    let (cx0, cx1) = (
        min[0].div_euclid(BLUEPRINT_CHUNK_SIZE),
        max[0].div_euclid(BLUEPRINT_CHUNK_SIZE),
    );
    let (cz0, cz1) = (
        min[2].div_euclid(BLUEPRINT_CHUNK_SIZE),
        max[2].div_euclid(BLUEPRINT_CHUNK_SIZE),
    );
    let mut merged = Vec::with_capacity(full.len());
    for cz in cz0..=cz1 {
        for cx in cx0..=cx1 {
            merged.extend(chunk_fn(cx, cz));
        }
    }
    merged.sort_by_key(|b| (b.pos[1], b.pos[2], b.pos[0]));
    assert_eq!(merged, full, "{label}: 16×16 区块并集与整块不一致");
}

fn loot_sets() -> (
    BTreeSet<&'static str>,
    BTreeSet<&'static str>,
    BTreeSet<&'static str>,
) {
    let ug = [
        MINESHAFT_LOOT.id,
        DUNGEON_LOOT.id,
        TRIAL_VAULT_STANDARD_LOOT.id,
        TRIAL_VAULT_OMINOUS_LOOT.id,
        ANCIENT_ROAD_LOOT.id,
    ];
    let ci = ALL_CINDER_LOOT_TABLES.iter().map(|t| t.id).collect();
    let vo = ALL_VOID_LOOT_TABLES.iter().map(|t| t.id).collect();
    (ug.into_iter().collect(), ci, vo)
}

fn verify_surface(x: Coord, y: Coord, z: Coord, rot: u8) {
    for kind in SurfaceStructureKind::ALL {
        let spec = surface_site_spec(kind);
        let camp_theme = (kind == SurfaceStructureKind::AbandonedCamp).then_some(CampTheme::Steppe);
        let a = SurfaceSiteAnchor {
            kind,
            x,
            y,
            z,
            size: spec.size,
            depth_below_ground: spec.depth_below_ground,
            rotation: rot,
            site_key: 0x0123_4567_89ab_cdef,
            camp_theme,
            loot_tables: spec.loot_tables,
        };
        let (min, max) = surface_site_bbox(&a);
        let full: Vec<_> = build_surface_blueprint(&a).into_iter().map(n_std).collect();
        let again: Vec<_> = build_surface_blueprint(&a).into_iter().map(n_std).collect();
        let allowed: BTreeSet<&str> = a.loot_tables.iter().copied().collect();
        let label = format!("surface:{kind:?}:r={rot}:({x},{y},{z})");
        check(
            &label,
            &full,
            &again,
            min,
            max,
            |cx, cz| surface_chunk(&a, cx, cz).into_iter().map(n_std).collect(),
            &allowed,
        );
    }
}

fn verify_ug(x: Coord, y: Coord, z: Coord, rot: u8, allowed: &BTreeSet<&str>) {
    for kind in UndergroundSiteKind::ALL {
        let spec = underground_site_spec(kind);
        let a = UndergroundSiteAnchor {
            kind,
            pos: BlockPos::new(x, y, z),
            size: spec.size,
            rotation: rot,
            site_key: 0x0fed_cba9_8765_4321,
            loot_tables: spec.loot_tables,
        };
        let (mn, mx) = underground_site_bbox(&a);
        let full: Vec<_> = build_underground_blueprint(&a)
            .into_iter()
            .map(n_ug)
            .collect();
        let again: Vec<_> = build_underground_blueprint(&a)
            .into_iter()
            .map(n_ug)
            .collect();
        let label = format!("ug:{kind:?}:r={rot}:({x},{y},{z})");
        check(
            &label,
            &full,
            &again,
            [mn.x, mn.y, mn.z],
            [mx.x, mx.y, mx.z],
            |cx, cz| ug_chunk(&a, cx, cz).into_iter().map(n_ug).collect(),
            allowed,
        );
    }
}

fn verify_cinder(x: Coord, y: Coord, z: Coord, rot: u8, allowed: &BTreeSet<&str>) {
    let cases = [
        (CinderSiteKind::Citadel, None),
        (CinderSiteKind::Bastion, Some(BastionLayout::Bridge)),
        (CinderSiteKind::Bastion, Some(BastionLayout::Stables)),
        (CinderSiteKind::Bastion, Some(BastionLayout::Housing)),
        (CinderSiteKind::Bastion, Some(BastionLayout::Treasury)),
    ];
    for (kind, bastion_layout) in cases {
        let spec = cinder_site_spec(kind);
        let a = CinderSiteAnchor {
            kind,
            bastion_layout,
            pos: BlockPos::new(x, y, z),
            size: spec.size,
            rotation: rot,
            site_key: 0x4349_4e44_4552_0007,
            loot_tables: spec.loot_tables,
        };
        let (mn, mx) = cinder_site_bbox(&a);
        let full: Vec<_> = build_cinder_blueprint(&a).into_iter().map(n_std).collect();
        let again: Vec<_> = build_cinder_blueprint(&a).into_iter().map(n_std).collect();
        let label = format!("cinder:{kind:?}:{bastion_layout:?}:r={rot}:({x},{y},{z})");
        check(
            &label,
            &full,
            &again,
            [mn.x, mn.y, mn.z],
            [mx.x, mx.y, mx.z],
            |cx, cz| cinder_chunk(&a, cx, cz).into_iter().map(n_std).collect(),
            allowed,
        );
    }
}

fn verify_void(x: Coord, y: Coord, z: Coord, rot: u8, allowed: &BTreeSet<&str>) {
    let cases = [
        (VoidSiteKind::WarpGrove, false),
        (VoidSiteKind::VoidCity, false),
        (VoidSiteKind::VoidCity, true),
        (VoidSiteKind::SkyShip, true),
    ];
    for (kind, ship) in cases {
        let spec = void_site_spec(kind);
        let tower_floors = if kind == VoidSiteKind::VoidCity { 3 } else { 0 };
        let a = VoidSiteAnchor {
            kind,
            pos: BlockPos::new(x, y, z),
            size: spec.size,
            rotation: rot,
            site_key: 0x564f_4944_0000_0009,
            tower_floors,
            has_sky_ship: kind == VoidSiteKind::SkyShip || ship,
            loot_tables: spec.loot_tables,
        };
        let (mn, mx) = void_site_bbox(&a);
        let full: Vec<_> = build_void_blueprint(&a).into_iter().map(n_std).collect();
        let again: Vec<_> = build_void_blueprint(&a).into_iter().map(n_std).collect();
        let label = format!("void:{kind:?}:ship={ship}:r={rot}:({x},{y},{z})");
        check(
            &label,
            &full,
            &again,
            [mn.x, mn.y, mn.z],
            [mx.x, mx.y, mx.z],
            |cx, cz| void_chunk(&a, cx, cz).into_iter().map(n_std).collect(),
            allowed,
        );
    }
}

#[test]
fn all_four_blueprint_modules_satisfy_contract_across_four_rotations() {
    assert!(validate_underground_tables().is_empty());
    assert!(validate_cinder_tables().is_empty());
    assert!(validate_void_tables().is_empty());
    let (ug, ci, vo) = loot_sets();
    for rot in 0..4_u8 {
        verify_surface(17, 72, -29, rot);
        verify_ug(-31, 16, 43, rot, &ug);
        verify_cinder(23, 48, -37, rot, &ci);
        verify_void(1203, 72, -1307, rot, &vo);
    }
}

#[test]
fn all_four_blueprint_modules_handle_large_coords_deterministically() {
    let (ug, ci, vo) = loot_sets();
    for (x, y, z) in LARGE_ORIGINS {
        verify_surface(x, y, z, 1);
        verify_ug(x, y, z, 2, &ug);
        verify_cinder(x, y, z, 3, &ci);
        verify_void(x, y, z, 0, &vo);
    }
}
