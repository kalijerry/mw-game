//! `mw-mainline` 裂隙门、圣所门座、归途星门阶段门控与远坐标接线集成测试。
//! 聚焦激活/归途流转、非法结构/重复激活/损坏字节拒收、步长无关确定性与 64 位 `Coord` 确定性。

use mw_coord::{coord, Coord, HORIZONTAL_LIMIT};
use mw_mainline::{
    decode_ledger, encode_ledger, find_portal_around, pedestal_positions, portal_pit_cells,
    sanctum_anchor, sanctum_bearing, sanctum_chamber_bounds, CompassDir, MainlineAct,
    MainlineError, MainlineLedger, PedestalOutcome as PO, PedestalState, PortalAxis, PortalCell,
    PortalError, PortalFrame, WardenPhase, WardenState, ALL_PEDESTALS_MASK, MAINLINE_SAVE_VERSION,
    MS_ALL_PEDESTALS_LIT, MS_CINDER_PORTAL_LIT, MS_RETURNED_VICTORY, MS_RIFT_SENTINEL_DEFEATED,
    MS_SANCTUM_LOCATED, MS_WARDEN_DEFEATED, SANCTUM_DEFAULT_Y, SANCTUM_MAX_DIST, SANCTUM_MIN_DIST,
    WARDEN_REGEN_HP,
};
use std::collections::BTreeMap;

type CellMap = BTreeMap<[Coord; 3], PortalCell>;

fn build_portal(frame: PortalFrame, corners: [bool; 4], fill: PortalCell) -> CellMap {
    let edges = frame.required_edge_cells().unwrap();
    let cs = frame.corner_cells().unwrap();
    let interior = frame.interior_cells().unwrap();
    edges
        .into_iter()
        .map(|p| (p, PortalCell::RiftStone))
        .chain(
            cs.into_iter()
                .zip(corners)
                .filter_map(|(p, k)| k.then_some((p, PortalCell::RiftStone))),
        )
        .chain(interior.into_iter().map(|p| (p, fill)))
        .collect()
}

fn read_cell(map: &CellMap, pos: [Coord; 3]) -> PortalCell {
    map.get(&pos).copied().unwrap_or(PortalCell::Air)
}

fn assert_rel_eq(a: [Coord; 3], base_a: [Coord; 3], b: [Coord; 3], base_b: [Coord; 3]) {
    let diff = |p: [Coord; 3], q: [Coord; 3]| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    assert_eq!(diff(a, base_a), diff(b, base_b));
}

#[test]
fn portal_activation_return_and_act_gating() {
    let mut ledger = MainlineLedger::new();
    assert_eq!(ledger.current_act(), MainlineAct::Act1CrystalGear);
    assert!(!ledger.record_return_victory(1_000) && ledger.victory_summary().is_none());
    let init = ledger.hud_snapshot(Some([0, 64, 0]));
    assert_eq!((init.act, init.pedestals_lit, init.victory), (1, 0, false));
    assert!(init.sanctum_hint.is_empty());

    // 4×5 门框激活前后校验（未点燃 -> 已点燃）与双轴搜索。
    for axis in [PortalAxis::X, PortalAxis::Z] {
        let frame = PortalFrame {
            origin: [16, 64, -24],
            axis,
        };
        let unlit = build_portal(frame, [false; 4], PortalCell::Air);
        let v0 = frame.validate(|p| read_cell(&unlit, p)).unwrap();
        assert!(!v0.already_lit && v0.frame_blocks == 10);
        let lit = build_portal(frame, [true, false, true, false], PortalCell::PortalFace);
        let v1 = frame.validate(|p| read_cell(&lit, p)).unwrap();
        assert!(v1.already_lit && v1.corners_filled == 2);
        let hit = find_portal_around(frame.cell_at(2, 2).unwrap(), |p| read_cell(&lit, p));
        assert_eq!(hit.map(|v| v.frame), Some(frame));
    }

    for (bit, act) in [
        (MS_CINDER_PORTAL_LIT, MainlineAct::Act2CinderRift),
        (MS_RIFT_SENTINEL_DEFEATED, MainlineAct::Act3SanctumGate),
    ] {
        assert_eq!(ledger.mark_milestone(bit), Ok(true));
        assert_eq!(ledger.current_act(), act);
    }
    let anchor = sanctum_anchor(2026);
    ledger.sanctum_anchor = Some(anchor);
    assert_eq!(ledger.mark_milestone(MS_SANCTUM_LOCATED), Ok(true));
    assert!(!ledger
        .hud_snapshot(Some([0, 64, 0]))
        .sanctum_hint
        .is_empty());
    let peds = pedestal_positions(anchor);
    for (i, pos) in peds[..3].iter().copied().enumerate() {
        let lit_count = (i + 1) as u8;
        assert_eq!(ledger.light_pedestal_at(anchor, pos), PO::Lit { lit_count });
        assert!(!ledger.has_milestone(MS_ALL_PEDESTALS_LIT));
        assert_eq!(ledger.current_act(), MainlineAct::Act3SanctumGate);
    }
    let last = ledger.light_pedestal_at(anchor, peds[3]);
    assert_eq!(last, PO::PortalOpened { lit_count: 4 });
    assert!(ledger.has_milestone(MS_ALL_PEDESTALS_LIT));
    assert_eq!(ledger.current_act(), MainlineAct::Act4VoidSanctum);
    // 首领未击败前禁止归途通关；击败后首次通关锁定摘要。
    assert!(!ledger.record_return_victory(10_000));
    (ledger.warden_spawned, ledger.warden) = (true, Some(WardenState::spawn(10_000)));
    ledger.record_death();
    let d = ledger.record_warden_defeat();
    assert!(d.newly_defeated && d.open_return_portal && d.grant_trophy);
    assert!(ledger.has_milestone(MS_WARDEN_DEFEATED));
    assert!(ledger.record_return_victory(25_000) && ledger.has_milestone(MS_RETURNED_VICTORY));
    assert!(!ledger.record_return_victory(99_000));
    ledger.record_death();
    let s = ledger.victory_summary().unwrap();
    assert_eq!((s.clear_ms, s.clear_count, s.death_count), (25_000, 1, 1));
}

#[test]
fn pedestal_duplicate_invalid_and_frame_rejections() {
    let anchor: [Coord; 3] = [128, SANCTUM_DEFAULT_Y, -256];
    let peds = pedestal_positions(anchor);
    let mut ledger = MainlineLedger::new();
    // 缺钥/未凑齐门座时不得提前打开圣所或注入未知里程碑。
    assert!(ledger.mark_milestone(1u32 << 20).is_err());
    assert!(!ledger.has_milestone(MS_ALL_PEDESTALS_LIT));
    for bad_idx in [4usize, 7, usize::MAX] {
        assert_eq!(ledger.light_pedestal(bad_idx), PO::InvalidTarget);
    }
    let bad_p = [anchor, [anchor[0] + 1, anchor[1], anchor[2]]];
    for pos in bad_p {
        assert_eq!(ledger.light_pedestal_at(anchor, pos), PO::InvalidTarget);
    }
    assert_eq!(ledger.pedestals.lit_mask, 0);

    // 乱序激活与重复激活幂等拒收；脏掩码拒收。
    let lit = |n| PO::Lit { lit_count: n };
    let seq = [2, 2, 0, 3, 1, 1];
    let exp = [
        lit(1),
        PO::AlreadyLit,
        lit(2),
        lit(3),
        PO::PortalOpened { lit_count: 4 },
        PO::AlreadyLit,
    ];
    for (idx, want) in seq.into_iter().zip(exp) {
        assert_eq!(ledger.light_pedestal(idx), want);
    }
    assert!(ledger.pedestals.all_lit());
    assert_eq!(ledger.light_pedestal_at(anchor, peds[2]), PO::AlreadyLit);
    for bad_mask in [ALL_PEDESTALS_MASK + 1, 0b1_0000, 0xFF] {
        assert!(PedestalState::from_mask(bad_mask).is_none());
    }

    // 非法门框：缺边、内口阻挡、64 位坐标溢出。
    let frame = PortalFrame {
        origin: [-16, 40, 20],
        axis: PortalAxis::X,
    };
    for missing in frame.required_edge_cells().unwrap() {
        let mut map = build_portal(frame, [true; 4], PortalCell::Air);
        map.remove(&missing);
        assert_eq!(
            frame.validate(|p| read_cell(&map, p)),
            Err(PortalError::MissingFrameBlock(missing))
        );
        assert!(find_portal_around(frame.cell_at(1, 2).unwrap(), |p| read_cell(&map, p)).is_none());
    }
    for obstacle in [PortalCell::Other, PortalCell::RiftStone] {
        let mut map = build_portal(frame, [false; 4], PortalCell::Air);
        let blocked = frame.cell_at(1, 3).unwrap();
        map.insert(blocked, obstacle);
        assert_eq!(
            frame.validate(|p| read_cell(&map, p)),
            Err(PortalError::BlockedInterior(blocked))
        );
    }
    let overflow = PortalFrame {
        origin: [Coord::MAX - 1, 0, 0],
        axis: PortalAxis::X,
    };
    assert_eq!(
        overflow.validate(|_| PortalCell::RiftStone),
        Err(PortalError::CoordinateOverflow)
    );
}

#[test]
fn ledger_codec_rejects_corrupt_bytes_and_bad_pedestals() {
    let mut base = MainlineLedger::new();
    base.sanctum_anchor = Some([-320, SANCTUM_DEFAULT_Y, 192]);
    base.light_pedestal(0);
    base.light_pedestal(3);
    let enc = encode_ledger(&base).unwrap();
    assert_eq!(decode_ledger(&enc).unwrap(), base);
    fn corrupt<T>(r: Result<T, MainlineError>) -> bool {
        matches!(r, Err(MainlineError::CorruptData(_)))
    }
    let bad: [&[u8]; 6] = [
        b"",
        &enc[..enc.len() - 5],
        br#"{"version":1,"unknown_field":1}"#,
        br#"{"milestones_mask":0}"#,
        br#"{"version":"1"}"#,
        br#"{"version":18446744073709551615}"#,
    ];
    assert!(bad.into_iter().all(|b| corrupt(decode_ledger(b))));
    for v in [0u32, MAINLINE_SAVE_VERSION + 1] {
        let j = format!(r#"{{"version":{v}}}"#);
        assert_eq!(
            decode_ledger(j.as_bytes()),
            Err(MainlineError::UnsupportedVersion(v))
        );
    }

    let mut dirty = base.clone();
    dirty.pedestals.lit_mask = 0b1_0011;
    assert!(corrupt(encode_ledger(&dirty)));
    (dirty.pedestals.lit_mask, dirty.milestones_mask) = (0, 1u32 << 31);
    let err = encode_ledger(&dirty);
    assert!(matches!(err, Err(MainlineError::InvalidMilestone(_))));
    let mut bad_clear = base;
    (bad_clear.cleared, bad_clear.clear_ms, bad_clear.clear_count) = (true, None, 0);
    assert!(corrupt(encode_ledger(&bad_clear)));
}

#[test]
fn sanctum_activation_and_regen_step_size_determinism() {
    let (min_sq, max_sq) = (
        (SANCTUM_MIN_DIST as i128).pow(2),
        (SANCTUM_MAX_DIST as i128).pow(2),
    );
    for seed in [i64::MIN, -987_654, 0, 42, 987_654, i64::MAX] {
        let a = sanctum_anchor(seed);
        assert_eq!((a, a[1]), (sanctum_anchor(seed), SANCTUM_DEFAULT_Y));
        assert!((min_sq..=max_sq).contains(&((a[0] as i128).pow(2) + (a[2] as i128).pow(2))));
    }
    let run = |step_ms: u64| -> (MainlineLedger, Vec<u8>, u32) {
        let mut ledger = MainlineLedger::new();
        let anchor = sanctum_anchor(77);
        ledger.sanctum_anchor = Some(anchor);
        let bits = MS_CINDER_PORTAL_LIT | MS_RIFT_SENTINEL_DEFEATED | MS_SANCTUM_LOCATED;
        ledger.mark_milestone(bits).unwrap();
        for p in pedestal_positions(anchor) {
            ledger.light_pedestal_at(anchor, p);
        }
        let mut boss = WardenState::spawn(1_000);
        boss.apply_hit(80);
        let (mut t, mut healed) = (1_000u64, 0u32);
        while t < 7_000 {
            t = (t + step_ms).min(7_000);
            healed += boss.advance(t, false).healed_hp;
        }
        (ledger.warden_spawned, ledger.warden) = (true, Some(boss));
        let bytes = encode_ledger(&ledger).unwrap();
        (ledger, bytes, healed)
    };
    let (base_l, base_b, base_h) = run(25);
    assert_eq!(base_h, WARDEN_REGEN_HP * 6);
    for step in [100, 500, 6_000] {
        assert_eq!(run(step), (base_l.clone(), base_b.clone(), base_h));
    }
    assert_eq!(base_l.warden.unwrap().phase, WardenPhase::Phase1);
}

#[test]
fn far_coord_portal_and_sanctum_determinism() {
    let origin: [Coord; 3] = [0, SANCTUM_DEFAULT_Y, 0];
    let (o_peds, o_pit) = (pedestal_positions(origin), portal_pit_cells(origin));
    let (o_min, o_max) = sanctum_chamber_bounds(origin);
    let (y, lim) = (SANCTUM_DEFAULT_Y, HORIZONTAL_LIMIT - 64);
    for anchor in [
        [1_000_000_000_000, y, -1_000_000_000_000],
        [-lim, y, lim],
        [lim, y, -lim],
    ] {
        let peds = pedestal_positions(anchor);
        for (a, b) in peds.into_iter().zip(o_peds) {
            assert_rel_eq(a, anchor, b, origin);
        }
        for (a, b) in portal_pit_cells(anchor).into_iter().zip(o_pit) {
            assert_rel_eq(a, anchor, b, origin);
        }
        let (bmin, bmax) = sanctum_chamber_bounds(anchor);
        assert_rel_eq(bmin, anchor, o_min, origin);
        assert_rel_eq(bmax, anchor, o_max, origin);
        let frame = PortalFrame {
            origin: anchor,
            axis: PortalAxis::Z,
        };
        let map = build_portal(frame, [false, true, false, true], PortalCell::Air);
        let v = frame.validate(|p| read_cell(&map, p)).unwrap();
        assert_eq!((v.frame_blocks, v.corners_filled), (12, 2));
        let found = find_portal_around(frame.cell_at(1, 1).unwrap(), |p| read_cell(&map, p));
        assert_eq!(found.map(|x| x.frame), Some(frame));
        let mut ledger = MainlineLedger::new();
        ledger.sanctum_anchor = Some(anchor);
        peds.into_iter().for_each(|p| {
            ledger.light_pedestal_at(anchor, p);
        });
        let back = decode_ledger(&encode_ledger(&ledger).unwrap()).unwrap();
        assert!(back.sanctum_anchor == Some(anchor) && back.pedestals.all_lit());
    }
    let far = sanctum_bearing([-HORIZONTAL_LIMIT, 64, 0], [HORIZONTAL_LIMIT, 24, 0]);
    let want = (
        CompassDir::East,
        (HORIZONTAL_LIMIT as u64) * 2,
        coord(0) + HORIZONTAL_LIMIT * 2,
    );
    assert_eq!((far.dir, far.horizontal_dist, far.delta_x), want);
}
