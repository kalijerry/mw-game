//! 海战表现模块定向单元测试：炮口火光与烟、水柱、命中碎片、装甲受击线索、进水与齐射性能边界。

use super::flood_water::WaterTile;
use super::*;
use mw_gun_deck::{GunFrame, GunState, Shot, Strike};
use mw_motion::Pose;
use mw_scene::scene::armor_overlay::ARMOR_FACES;

fn ready_turret(space: u32, heavy: bool) -> GunState {
    GunState {
        space,
        ring: [0, 2, 0],
        yaw: 0,
        pitch: 0,
        breech: 1,
        left: 0,
        heavy,
        facing: 270_000,
        barrel: 4,
    }
}

#[test]
fn muzzle_blast_fires_only_on_shot_not_on_initial_sync_or_unload() {
    let mut host = NavalFxHost::default();
    let mut frame = GunFrame {
        dim: "overworld".into(),
        step: 100,
        turrets: vec![ready_turret(7, true)],
        ..Default::default()
    };
    host.on_gun_frame(&frame, None);
    assert!(host.take_naval_cues().is_empty(), "首帧同步不能误报开炮");

    // 主动退弹不触发炮口火光与炮声。
    host.mark_unloading(7, [0, 2, 0]);
    frame.step = 101;
    frame.turrets[0].breech = 0;
    host.on_gun_frame(&frame, None);
    assert!(host.take_naval_cues().is_empty(), "退弹不应产生开炮特效");

    // 重新装好后再开火，应产出重炮炮口火光与烟。
    frame.step = 110;
    frame.turrets[0].breech = 1;
    frame.turrets[0].left = 0;
    host.on_gun_frame(&frame, None);
    assert!(host.take_naval_cues().is_empty());

    frame.step = 111;
    frame.turrets[0].breech = 0;
    frame.shells.push(Shot {
        id: 42,
        at: [5.0, 70.0, -4.0],
        velocity: [0.0, 4.0, -90.0],
        heavy: true,
    });
    host.on_gun_frame(&frame, None);
    let cues = host.take_naval_cues();
    assert_eq!(cues.len(), 1);
    assert_eq!(cues[0].kind, NavalFxKind::MuzzleHeavy);
    assert!(cues[0].heavy);
    assert_eq!(host.bursts.len(), 1);
}

#[test]
fn strikes_emit_water_column_and_hull_hit_once_and_cap_salvo() {
    let mut host = NavalFxHost::default();
    let mut frame = GunFrame {
        dim: "overworld".into(),
        step: 50,
        ..Default::default()
    };
    host.on_gun_frame(&frame, None);

    frame.step = 51;
    frame.shells.push(Shot {
        id: 9,
        at: [0.0, 68.0, -20.0],
        velocity: [0.0, -2.0, -80.0],
        heavy: true,
    });
    host.on_gun_frame(&frame, None);
    let _ = host.take_naval_cues();

    frame.step = 55;
    frame.shells.clear();
    frame.events = vec![
        Strike {
            id: 9,
            step: 55,
            at: [0.0, 66.0, -22.0],
            kind: 0,
            space: 0,
        },
        Strike {
            id: 9,
            step: 55,
            at: [0.0, 66.0, -24.0],
            kind: 2,
            space: 8,
        },
    ];
    host.on_gun_frame(&frame, None);
    host.on_gun_frame(&frame, None);
    let cues = host.take_naval_cues();
    assert_eq!(cues.len(), 2);
    assert_eq!(cues[0].kind, NavalFxKind::WaterColumn);
    assert!(cues[0].heavy);
    assert_eq!(cues[1].kind, NavalFxKind::HullHit);
    assert_eq!(cues[1].space, 8);

    // 压测 320 次爆发，必须收敛在 MAX_BURSTS 以内。
    for i in 0..320u64 {
        frame.step = 60 + i;
        frame.events.push(Strike {
            id: 100 + i,
            step: 60 + i,
            at: [i as f64 * 0.5, 66.0, -30.0],
            kind: (i % 3) as u8,
            space: if i % 3 == 2 { 8 } else { 0 },
        });
        host.on_gun_frame(&frame, None);
    }
    assert!(host.bursts.len() <= MAX_BURSTS);
    host.tick(2.0);
    assert!(host.bursts.is_empty(), "到期后应全部回收");
}

#[test]
fn armor_fx_cues_map_spark_smoke_and_seam_burst() {
    let mut host = NavalFxHost::default();
    let kinds = [
        (ArmorFxKind::Spark, NavalFxKind::ArmorSpark),
        (ArmorFxKind::Smoke, NavalFxKind::ArmorSmoke),
        (ArmorFxKind::SeamBurst, NavalFxKind::SeamBurst),
    ];
    let normal = ARMOR_FACES[2].0;
    for (i, (src, _)) in kinds.iter().enumerate() {
        host.consume_armor_cue(ArmorFxCue {
            space: SpaceKey(5),
            at: glam::DVec3::new(i as f64, 66.0, -18.0),
            normal: glam::Vec3::new(normal[0] as f32, normal[1] as f32, normal[2] as f32),
            kind: *src,
            intensity: 0.8,
        });
    }
    assert_eq!(host.drain_armor_cues().len(), 3);
    let naval = host.take_naval_cues();
    assert_eq!(naval.len(), 3);
    for (got, (_, expected)) in naval.iter().zip(kinds.iter()) {
        assert_eq!(got.kind, *expected);
        assert_eq!(got.space, 5);
    }
    assert_eq!(host.bursts.len(), 3);
    let _ = Pose::REST;
}

fn test_draw(rev: u64) -> draw::Draw {
    draw::Draw {
        revision: rev,
        chunks: BTreeMap::new(),
        cube: mw_scene::voxel::held::cube(),
        t: draw::Tiles {
            fire: 1,
            foam: 2,
            water: 3,
            smoke: 4,
            scorch: 5,
            steel: 6,
            wood: 7,
        },
    }
}

#[test]
fn naval_fx_meshes_build_water_column_flood_indicator_and_salvo_budget() {
    let mut draw = test_draw(1);
    // 重炮落水在半程时应形成超过 5 格高的水柱与白沫环。
    let col = Burst {
        kind: NavalFxKind::WaterColumn,
        at: [8.0, 66.0, -24.0],
        dir: [0.0, 1.0, 0.0],
        intensity: 1.0,
        heavy: true,
        age: NavalFxKind::WaterColumn.duration() * 0.5,
        duration: NavalFxKind::WaterColumn.duration(),
        seed: 7,
    };
    draw.burst(&col);
    let mut max_y = f32::MIN;
    let mut col_verts = 0usize;
    for mesh in draw.chunks.values() {
        assert!(mesh.opaque.is_valid());
        let oy = mesh.origin()[1] as f32;
        for v in &mesh.opaque.vertices {
            max_y = max_y.max(oy + v.pos[1]);
        }
        col_verts += mesh.opaque.vertices.len();
    }
    assert!(col_verts > 400, "水柱顶点应充足：{col_verts}");
    assert!(max_y - 66.0 > 5.5, "重炮水柱高度应 > 5.5 格：{max_y}");

    // 进水水面逐格铺在舱里，沉到水下的不画。
    let mut flood_draw = test_draw(2);
    let tile = |x| WaterTile {
        cell: [x, 65, 0],
        height: 0.5,
        wall: false,
    };
    let flood = FloodVisual {
        place: mw_scene::voxel::Placement::REST,
        water: vec![tile(0), tile(1), tile(2)],
        pct: 0.42,
        seed: 9,
    };
    flood_draw.flood_visual(&flood, 1.2, &|p| p.x > 2.0);
    let flood_verts: usize = flood_draw
        .chunks
        .values()
        .map(|m| {
            assert!(m.opaque.is_valid());
            m.opaque.vertices.len()
        })
        .sum();
    assert_eq!(flood_verts, 2 * 24, "两格舱水，泡在海里的那格不画");

    // 32 处大船齐射并发爆发的 CPU 网格构建耗时测量。
    let mut host = NavalFxHost::default();
    let kinds = [
        NavalFxKind::MuzzleHeavy,
        NavalFxKind::WaterColumn,
        NavalFxKind::ArmorSpark,
        NavalFxKind::SeamBurst,
    ];
    for i in 0..32u64 {
        let kind = kinds[(i % 4) as usize];
        host.push_burst(
            kind,
            [i as f64 * 2.0, 66.0, -20.0],
            [0.0, 0.2, -1.0],
            0.95,
            true,
        );
    }
    host.tick(0.12);
    let start = std::time::Instant::now();
    let mut salvo_draw = test_draw(3);
    for b in &host.bursts {
        salvo_draw.burst(b);
    }
    let elapsed = start.elapsed();
    let total_verts: usize = salvo_draw
        .chunks
        .values()
        .map(|m| m.opaque.vertices.len())
        .sum();
    let total_tris: usize = salvo_draw
        .chunks
        .values()
        .map(|m| m.opaque.indices.len() / 3)
        .sum();
    eprintln!(
        "salvo-32 bench: {:.3} ms, chunks={}, verts={total_verts}, tris={total_tris}",
        elapsed.as_secs_f64() * 1000.0,
        salvo_draw.chunks.len()
    );
    assert!(total_verts > 0 && elapsed.as_millis() < 250);
}
