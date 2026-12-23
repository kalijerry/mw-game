//! `armor_draw` 单元测试：增量更新、LOD 裁剪、纯接缝叠加层与火花/断缝爆裂线索。

use super::*;
use mw_fleet::{pack_armor_delta, CellDamage};
use mw_scene::scene::armor_overlay::ARMOR_FACES;
use mw_world::Coord;

fn sample_state(dent_q: i16, strain_q: u16, severed: Option<SeamId>) -> ArmorState {
    let mut s = ArmorState::new();
    s.set_cell_damage(
        [1, 0, 2],
        CellDamage {
            dent_q,
            strain_q,
            normal_offset: [0.0, 0.9, 0.4],
        },
    );
    if let Some(seam) = severed {
        s.mark_seam_severed(seam);
    }
    s.advance_rev();
    s
}

#[test]
fn incremental_sync_updates_overlay_and_emits_fx_only_on_change() {
    let mut host = ArmorDrawHost::default();
    let key = SpaceKey(7);
    let place = Placement::REST;
    let light = [0.2, 0.9];

    let s1 = sample_state(-200, 120, None);
    let dirty1 = host.sync_state(key, &s1, None, None, place, light);
    assert!(dirty1.contains(&ChunkPos::new(0, 0, 0)));
    let fx1 = host.take_fx_cues();
    assert_eq!(fx1.len(), 1);
    assert_eq!(fx1[0].kind, ArmorFxKind::Spark);

    // 同一 rev 与签名再次同步：零脏区块、零重复粒子。
    let dirty_same = host.sync_state(key, &s1, None, None, place, light);
    assert!(dirty_same.is_empty());
    assert!(host.take_fx_cues().is_empty());

    // 进一步凹陷且触发断缝：产生火花 + 烟尘 + 断缝爆裂。
    let s2 = sample_state(-650, 420, Some(SeamId(3)));
    let dirty2 = host.sync_state(key, &s2, None, None, place, light);
    assert!(dirty2.contains(&ChunkPos::new(0, 0, 0)));
    let fx2 = host.take_fx_cues();
    assert!(fx2.iter().any(|c| c.kind == ArmorFxKind::Spark));
    assert!(fx2.iter().any(|c| c.kind == ArmorFxKind::Smoke));
    assert!(fx2.iter().any(|c| c.kind == ArmorFxKind::SeamBurst));
}

#[test]
fn lod_culls_subtle_dents_and_keeps_broken_seams() {
    let mut host = ArmorDrawHost::default();
    host.set_lod(ArmorOverlayLod {
        detail_distance: 20.0,
        max_distance: 80.0,
        min_dent: 0.05,
        min_damage: 0.15,
        priority_damage: 0.75,
        priority_scorch: 0.50,
    });
    let (subtle_key, broken_key) = (SpaceKey(1), SpaceKey(2));
    host.sync_state(
        subtle_key,
        &sample_state(-150, 50, None),
        None,
        None,
        Placement::REST,
        [0.0, 1.0],
    );
    host.sync_state(
        broken_key,
        &sample_state(-150, 50, Some(SeamId(9))),
        None,
        None,
        Placement::REST,
        [0.0, 1.0],
    );

    // 近距离保留两者。
    host.rebuild_combined(DVec3::new(1.5, 5.0, 2.5), &[subtle_key, broken_key]);
    assert_eq!(host.overlay_list().quad_count(), 2);

    // 中距离裁剪细微凹陷，保留断缝裂口。
    host.rebuild_combined(DVec3::new(1.5, 40.0, 2.5), &[subtle_key, broken_key]);
    assert_eq!(host.overlay_list().quad_count(), 1);

    // 超出 max_distance 全部裁剪。
    host.rebuild_combined(DVec3::new(1.5, 120.0, 2.5), &[subtle_key, broken_key]);
    assert!(host.overlay_list().is_empty());
}

#[test]
fn remote_delta_stream_updates_mirror_and_pure_seam_overlay() {
    let mut host = ArmorDrawHost::default();
    let key = SpaceKey(11);
    let mut seam_map = BTreeMap::new();
    seam_map.insert(SeamId(5), ([3, 1, 0], 2));
    host.set_seam_map(key, seam_map);

    let mut tracker = mw_fleet::ArmorSyncTracker::new();
    let mut server = ArmorState::new();
    server.set_seam_damage_q(SeamId(5), 25_000);
    let delta = tracker.drain_delta(&mut server).expect("delta");
    let view = pack_armor_delta(key, &delta);

    let spaces = Spaces::default();
    host.apply_remote_deltas(&[view], &spaces, None, &|_| Some(Placement::REST));

    let list = host
        .update_vehicle_overlay(key, Placement::REST, [0.0, 1.0], DVec3::new(3.5, 6.0, 0.5))
        .expect("overlay");
    assert_eq!(list.quad_count(), 1);
    assert_eq!(list.vertices[0].pos[0] as Coord, 3);
    assert_eq!(ARMOR_FACES.len(), 6);
    assert_eq!(
        build::project_strip_axis([0, 0, 1], 2),
        mw_scene::scene::armor_overlay::StripAxis::V
    );
    assert_eq!(
        build::project_strip_axis([1, 0, 0], 2),
        mw_scene::scene::armor_overlay::StripAxis::U
    );
}

#[test]
fn fx_queue_caps_at_max_and_drops_oldest() {
    let mut host = ArmorDrawHost::default();
    let key = SpaceKey(12);
    let total = build::MAX_FX_CUES + 20;
    let seam_map: BTreeMap<_, _> = (0..total)
        .map(|i| (SeamId(i as u32), ([i as i32, 0, 0], 2u8)))
        .collect();
    host.set_seam_map(key, seam_map);
    for i in 0..total {
        let mut s = ArmorState::new();
        s.mark_seam_severed(SeamId(i as u32));
        s.set_rev(i as u64 + 1);
        host.sync_state(key, &s, None, None, Placement::REST, [0.0, 1.0]);
    }
    let cues = host.take_fx_cues();
    assert_eq!(cues.len(), build::MAX_FX_CUES);
    assert!(cues.iter().all(|c| c.kind == ArmorFxKind::SeamBurst));
    // 最旧的 20 条应已被淘汰，队首对应第 20 号断缝（x = 20.5），队尾对应最后一条。
    assert_eq!(cues[0].at.x, 20.5);
    assert_eq!(cues[cues.len() - 1].at.x, (total - 1) as f64 + 0.5);
    assert!(host.take_fx_cues().is_empty());
}

#[test]
fn remote_delta_retains_dirty_chunks_for_subsequent_sync_state() {
    let mut host = ArmorDrawHost::default();
    let key = SpaceKey(13);
    let mut tracker = mw_fleet::ArmorSyncTracker::new();
    let mut server = ArmorState::new();
    server.set_cell_damage(
        [18, 0, 2],
        CellDamage {
            dent_q: -450,
            strain_q: 200,
            normal_offset: [0.0, 1.0, 0.0],
        },
    );
    let delta = tracker.drain_delta(&mut server).expect("delta");
    let view = pack_armor_delta(key, &delta);

    let spaces = Spaces::default();
    host.apply_remote_deltas(&[view], &spaces, None, &|_| Some(Placement::REST));

    // 模拟联机端 Playback::take 已更新到同一修订与签名，下一帧 sync_state 仍必须取出脏区块。
    let mut mirrored = server.clone();
    mirrored.set_rev(delta.rev);
    let dirty = host.sync_state(key, &mirrored, None, None, Placement::REST, [0.0, 1.0]);
    assert!(dirty.contains(&ChunkPos::new(1, 0, 0)));

    // 消费后再次同步同修订应为空。
    let empty = host.sync_state(key, &mirrored, None, None, Placement::REST, [0.0, 1.0]);
    assert!(empty.is_empty());
}
