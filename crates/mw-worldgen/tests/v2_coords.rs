//! 固定公开种子（`42`、`2026`）的原型最近坐标巡检清单：
//! 覆盖 8 类地表地貌、6 类耦合入口与 9 类地下洞穴原型（含晶洞与盐丘双变体）。

use std::collections::BTreeMap;

use mw_world::Registry;
use mw_worldgen::cave_aquifer::aquifer_for_node;
use mw_worldgen::cave_basalt::tube_for_node;
use mw_worldgen::cave_geode::{geode_for_node, GeodeKind};
use mw_worldgen::cave_graph::region_nodes;
use mw_worldgen::cave_karst::{a1_spec_from_node, a2_spec_from_node};
use mw_worldgen::cave_mask::CaveKind;
use mw_worldgen::cave_tectonic::{build_fungal_vault, dome_for_node, fault_for_node};
use mw_worldgen::cave_thermal::thermal_for_node;
use mw_worldgen::generator::WorldGen;
use mw_worldgen::landforms::{
    alluvial, bridge3d, glacial, karst, mesa_slot, shelter, travertine_surface, volcano_coast,
    yardang,
};
use mw_worldgen::lava_v2::LavaV2Config;
use mw_worldgen::portals::{DefaultPortals, PortalKind, PortalSource};
use mw_worldgen::province::LayeredProvinces;
use mw_worldgen::surface_ctx::{NoExclusion, SurfaceCtx};
use mw_worldgen::Palette;

fn update_nearest(
    map: &mut BTreeMap<&'static str, (i64, i64, i64)>,
    key: &'static str,
    pos: (i64, i64, i64),
) {
    let d2 = |p: (i64, i64, i64)| p.0 * p.0 + p.2 * p.2;
    match map.get(key) {
        Some(&old) if d2(old) <= d2(pos) => {}
        _ => {
            map.insert(key, pos);
        }
    }
}

fn scan_surface(ctx: &SurfaceCtx, found: &mut BTreeMap<&'static str, (i64, i64, i64)>) {
    for cz in -60..=60_i64 {
        for cx in -60..=60_i64 {
            if let Some(t) = karst::tower_in_cell(ctx, cx, cz) {
                update_nearest(found, "S1_karst_tower", (t.cx, t.base, t.cz));
            }
            if let Some(h) = yardang::hoodoo_in_cell(ctx, cx, cz) {
                update_nearest(found, "S3_yardang_hoodoo", (h.cx, h.base, h.cz));
            }
            if let Some(s) = shelter::shelter_in_cell(ctx, cx, cz) {
                update_nearest(found, "S8_cliff_shelter", s.anchor);
            }
            if let Some(st) = volcano_coast::seastack_in_cell(ctx, cx, cz) {
                update_nearest(found, "S6_seastack", (st.center.0, 64, st.center.1));
            }
            if cx.abs() <= 20 && cz.abs() <= 20 {
                if let Some(br) = bridge3d::bridge_in_cell(ctx, cx, cz) {
                    update_nearest(found, "S1_stone_bridge", br.p1);
                }
                if let Some(c) = glacial::cirque_in_cell(ctx, cx, cz) {
                    let (x, z) = c.cell_center.1;
                    update_nearest(found, "S4_glacial_cirque", (x, c.levels.0, z));
                }
                if let Some(t) = travertine_surface::site_in_cell(ctx, cx, cz) {
                    let (x, z) = t.cell_center.1;
                    update_nearest(found, "S5_travertine_pool", (x, t.geom.1, z));
                }
                if let Some(v) = volcano_coast::volcano_in_cell(ctx, cx, cz) {
                    let (x, z) = v.center;
                    update_nearest(found, "S6_volcano_crater", (x, v.rim_y, z));
                }
                if let Some(o) = alluvial::oxbow_in_cell(ctx, cx, cz) {
                    let (x, z) = o.center;
                    update_nearest(found, "S7_oxbow_lake", (x, 62, z));
                }
            }
        }
    }
    if !found.contains_key("S4_glacial_cirque") {
        for cz in -40..=40_i64 {
            for cx in -40..=40_i64 {
                if let Some(c) = glacial::cirque_in_cell(ctx, cx, cz) {
                    let (x, z) = c.cell_center.1;
                    update_nearest(found, "S4_glacial_cirque", (x, c.levels.0, z));
                }
            }
        }
    }
    for z in (-1600..=1600_i64).step_by(32) {
        for x in (-1600..=1600_i64).step_by(32) {
            if let Some(m) = mesa_slot::mesa_column_at(ctx, x, z) {
                update_nearest(found, "S2_mesa_slot", (x, m.top_h, z));
            }
        }
    }
}

fn scan_underground(
    seed: i64,
    gen: &WorldGen,
    found: &mut BTreeMap<&'static str, (i64, i64, i64)>,
) {
    let gc = gen.ctx();
    for p in DefaultPortals.portals_in(&gc, -1200, -1200, 1200, 1200) {
        let key = match p.kind {
            PortalKind::Sinkhole => "P1_sinkhole",
            PortalKind::SinkingStream => "P2_sinking_stream",
            PortalKind::ResurgenceSpring => "P3_resurgence_spring",
            PortalKind::CliffMouth => "P4_cliff_mouth",
            PortalKind::SeaCave => "P5_sea_cave",
            PortalKind::ThermalFissure => "P6_thermal_fissure",
        };
        update_nearest(found, key, p.anchor);
    }
    for rz in -8..=8_i64 {
        for rx in -8..=8_i64 {
            for n in region_nodes(seed, rx, rz) {
                let s = gc.height.surface(seed, n.x, n.z);
                match n.kind {
                    CaveKind::A1Sinkhole => {
                        let a = a1_spec_from_node(seed, &n, s);
                        update_nearest(found, "A1_sinkhole", (a.cx, a.y_top, a.cz));
                    }
                    CaveKind::A2Travertine => {
                        let a = a2_spec_from_node(seed, &n, s);
                        update_nearest(found, "A2_travertine", (a.x0, a.y_top, a.z0));
                    }
                    CaveKind::A3CollapseDome if dome_for_node(seed, &n, s).is_some() => {
                        update_nearest(found, "A3_collapse_dome", (n.x, n.y, n.z));
                    }
                    CaveKind::A4FaultRift if fault_for_node(seed, &n).is_some() => {
                        update_nearest(found, "A4_fault_rift", (n.x, n.y, n.z));
                    }
                    CaveKind::A5FungalVault if build_fungal_vault(seed, &n, s).is_some() => {
                        update_nearest(found, "A5_fungal_vault", (n.x, n.y, n.z));
                    }
                    CaveKind::A6BasaltTube
                        if tube_for_node(seed, &n, LavaV2Config::default()).is_some() =>
                    {
                        update_nearest(found, "A6_basalt_tube", (n.x, n.y, n.z));
                    }
                    CaveKind::A7Aquifer if aquifer_for_node(seed, &n).is_some() => {
                        update_nearest(found, "A7_aquifer", (n.x, n.y, n.z));
                    }
                    CaveKind::A8Geode | CaveKind::A8Halite => {
                        if let Some(g) = geode_for_node(seed, &n) {
                            let k = match g.kind {
                                GeodeKind::Geode { .. } => "A8_geode",
                                GeodeKind::SaltDome { .. } => "A8_salt_dome",
                            };
                            update_nearest(found, k, g.center);
                        }
                    }
                    CaveKind::A9Geothermal if thermal_for_node(seed, &n).is_some() => {
                        update_nearest(found, "A9_geothermal", (n.x, n.y, n.z));
                    }
                    _ => {}
                }
            }
        }
    }
}

/// 定位并输出公开种子 `42`、`2026` 下全部地表、入口与地下原型的最近坐标。
#[test]
fn fixed_seed_prototype_coordinate_survey() {
    let provs = LayeredProvinces::default();
    let required = [
        "S1_karst_tower",
        "S1_stone_bridge",
        "S2_mesa_slot",
        "S3_yardang_hoodoo",
        "S4_glacial_cirque",
        "S5_travertine_pool",
        "S6_volcano_crater",
        "S6_seastack",
        "S7_oxbow_lake",
        "S8_cliff_shelter",
        "P1_sinkhole",
        "P2_sinking_stream",
        "P3_resurgence_spring",
        "P4_cliff_mouth",
        "P5_sea_cave",
        "P6_thermal_fissure",
        "A1_sinkhole",
        "A2_travertine",
        "A3_collapse_dome",
        "A4_fault_rift",
        "A5_fungal_vault",
        "A6_basalt_tube",
        "A7_aquifer",
        "A8_geode",
        "A8_salt_dome",
        "A9_geothermal",
    ];
    for seed in [42_i64, 2026_i64] {
        let mut reg = Registry::new();
        let palette = Palette::register(&mut reg).unwrap();
        let gen = WorldGen::standard(seed, palette);
        let gc = gen.ctx();
        let ctx = SurfaceCtx {
            gen: &gc,
            provinces: &provs,
            portals: &DefaultPortals,
            exclusions: &NoExclusion,
        };
        let mut found = BTreeMap::new();
        scan_surface(&ctx, &mut found);
        scan_underground(seed, &gen, &mut found);
        println!("=== seed={seed} ({} entries) ===", found.len());
        for (k, (x, y, z)) in &found {
            println!("  {k:22} ({x}, {y}, {z})");
        }
        for req in required {
            assert!(found.contains_key(req), "seed={seed} 缺少原型 {req}");
        }
    }
}
