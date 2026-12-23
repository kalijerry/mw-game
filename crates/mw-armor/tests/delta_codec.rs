//! `mw-armor` 服务端权威量化增量快照与版本化稀疏二进制编解码测试。
use mw_armor::codec::{
    decode_delta, decode_state, encode_delta, encode_state, ARMOR_CODEC_VERSION,
};
use mw_armor::delta::{apply_delta, build_delta, build_full_snapshot, ArmorDelta, SeamDeltaEntry};
use mw_armor::{
    compile_topology, AnchorId, ArmorBudgetConfig, ArmorError, ArmorState, CellDamage, CellInput,
    SeamId, StripAxis, StripId,
};
use mw_physics::{ArmorMaterialDef, MaterialId};

fn cell_dmg(dent_q: i16, strain_q: u16, normal_offset: [f32; 3]) -> CellDamage {
    CellDamage {
        dent_q,
        strain_q,
        normal_offset,
    }
}

fn seam_entry(id: u32, damage_q: u16, severed: bool, eta: Option<f32>) -> SeamDeltaEntry {
    SeamDeltaEntry {
        seam_id: SeamId(id),
        damage_q,
        severed,
        efficiency_override: eta,
        patch_anchor: None,
    }
}

fn sample_damaged_state() -> ArmorState {
    let mut s = ArmorState::new();
    s.set_cell_damage([1, 0, 2], cell_dmg(-120, 340, [0.0, 0.98, 0.199]));
    s.set_cell_damage([0, 0, 1], cell_dmg(45, 80, [0.0; 3]));
    s.set_seam_damage_q(SeamId(3), 12_345);
    s.set_seam_damage_q(SeamId(7), u16::MAX);
    s.mark_seam_severed(SeamId(7));
    s.set_seam_efficiency_override(SeamId(5), Some(0.45));
    s.insert_patch_anchor(SeamId(9), AnchorId(42));
    s.set_strip_buckled(StripId(2), true);
    s.enqueue_unzip(SeamId(11));
    s.enqueue_unzip(SeamId(4));
    s.advance_rev();
    s
}

#[test]
fn delta_roundtrip_and_idempotent_rev_protection() {
    let (mut server, mut client, budget) = (
        ArmorState::new(),
        ArmorState::new(),
        ArmorBudgetConfig::default(),
    );
    server.set_cell_damage([2, 0, 0], cell_dmg(-250, 500, [0.1, 0.99, 0.0]));
    server.set_seam_damage_q(SeamId(1), 9_000);
    server.set_seam_damage_q(SeamId(2), u16::MAX);
    server.mark_seam_severed(SeamId(2));
    server.insert_patch_anchor(SeamId(4), AnchorId(7));
    server.advance_rev();

    let decoded = decode_delta(&encode_delta(&build_delta(&server)), &budget).unwrap();
    server.clear_dirty();
    assert!(apply_delta(&mut client, &decoded));
    assert_eq!(client.rev(), server.rev());
    assert_eq!(client.cells(), server.cells());
    assert_eq!(client.seam_damages(), server.seam_damages());
    assert_eq!(client.severed_seams(), server.severed_seams());
    assert_eq!(client.patch_anchors(), server.patch_anchors());
    assert!(client.dirty_cells().is_empty() && client.dirty_seams().is_empty());

    // 重复 rev 与更旧 rev 均幂等忽略
    assert!(!apply_delta(&mut client, &decoded));
    let mut stale = decoded.clone();
    stale.rev = 0;
    stale.cells.clear();
    stale.is_full = true;
    assert!(!apply_delta(&mut client, &stale));
    assert_eq!(client.cells(), server.cells());
    assert_eq!(client.rev(), 1);

    // 维修归零与焊接覆盖也通过增量同步清除客户端镜像对应记录
    server.set_cell_damage([2, 0, 0], CellDamage::default());
    server.clear_seam_severed(SeamId(2));
    server.set_seam_damage_q(SeamId(2), 0);
    server.set_seam_efficiency_override(SeamId(2), Some(0.5));
    server.advance_rev();
    let repair_delta = decode_delta(&encode_delta(&build_delta(&server)), &budget).unwrap();
    server.clear_dirty();
    assert!(apply_delta(&mut client, &repair_delta));
    assert_eq!(client.cell_damage([2, 0, 0]), None);
    assert!(!client.is_seam_severed(SeamId(2)));
    assert_eq!(client.seam_damage_q(SeamId(2)), 0);
    assert_eq!(client.seam_efficiency_override(SeamId(2)), Some(0.5));
    assert_eq!(client.rev(), 2);
}

#[test]
fn full_snapshot_replaces_late_joiner_state() {
    let mut server = sample_damaged_state();
    server.clear_dirty();
    let snap = decode_delta(
        &encode_delta(&build_full_snapshot(&server)),
        &ArmorBudgetConfig::default(),
    )
    .unwrap();
    assert!(snap.is_full);

    let mut late = ArmorState::new();
    late.set_cell_damage([99, 99, 99], cell_dmg(10, 10, [0.0; 3]));
    late.set_seam_damage_q(SeamId(20), 500);
    late.mark_seam_severed(SeamId(20));

    assert!(apply_delta(&mut late, &snap));
    assert_eq!(late.rev(), server.rev());
    assert_eq!(late.cells(), server.cells());
    assert_eq!(late.seam_damages(), server.seam_damages());
    assert_eq!(late.severed_seams(), server.severed_seams());
    assert_eq!(late.patch_anchors(), server.patch_anchors());
    assert_eq!(late.cell_damage([99, 99, 99]), None);
    assert!(!late.is_seam_severed(SeamId(20)));
}

#[test]
fn state_sparse_roundtrip_and_clean_4096_vehicle_header_only() {
    let budget = ArmorBudgetConfig::default();
    let mat = MaterialId::new("steel").unwrap();
    let def = ArmorMaterialDef::baseline_steel();
    let cells: Vec<CellInput> = (0..16)
        .flat_map(|x| (0..16).flat_map(move |z| (0..16).map(move |y| [x, y, z])))
        .map(|cell| CellInput {
            cell,
            material: mat.clone(),
            axis: StripAxis::X,
            plate_normal: [0, 1, 0],
            thickness: 1.0,
            armor_def: def,
        })
        .collect();
    assert_eq!(cells.len(), 4096);
    compile_topology(&cells, &budget).expect("4096 格拓扑编译成功");

    let clean = ArmorState::new();
    let clean_bytes = encode_state(&clean);
    assert_eq!(clean_bytes.len(), 15);
    assert_eq!(decode_state(&clean_bytes, &budget).unwrap(), clean);

    let mut damaged = sample_damaged_state();
    damaged.clear_dirty();
    let restored = decode_state(&encode_state(&damaged), &budget).expect("稀疏存档解码成功");
    assert_eq!(restored, damaged);
    assert_eq!(restored.pending_unzip(), &[SeamId(11), SeamId(4)]);
    assert!(restored.is_active());
}

#[test]
fn bandwidth_budget_for_local_16_entry_hit() {
    let budget = ArmorBudgetConfig::default();
    let mut state = ArmorState::new();
    for i in 0..8 {
        state.set_cell_damage(
            [i, 0, 0],
            cell_dmg(-(i as i16 + 1) * 15, (i as u16 + 1) * 20, [0.0; 3]),
        );
        state.set_seam_damage_q(SeamId(i as u32), (i as u16 + 1) * 1200);
    }
    state.mark_seam_severed(SeamId(7));
    state.advance_rev();

    let delta = build_delta(&state);
    let encoded = encode_delta(&delta);
    assert_eq!(delta.cells.len() + delta.seams.len(), 16);
    // 23B 头 + 8*17B 格 + 8*7B 缝 = 215B
    assert_eq!(encoded.len(), 215);
    assert_eq!(decode_delta(&encoded, &budget).unwrap(), delta);
}

#[test]
fn malformed_inputs_return_codec_error_without_panic() {
    let budget = ArmorBudgetConfig::default();
    let state_raw = encode_state(&sample_damaged_state());
    let delta_raw = encode_delta(&build_full_snapshot(&sample_damaged_state()));
    fn is_codec_err<T>(r: Result<T, ArmorError>) -> bool {
        matches!(r, Err(ArmorError::Codec(_)))
    }

    for cut in 0..state_raw.len() {
        assert!(is_codec_err(decode_state(&state_raw[..cut], &budget)));
    }
    for cut in 0..delta_raw.len() {
        assert!(is_codec_err(decode_delta(&delta_raw[..cut], &budget)));
    }
    let mut trailing = state_raw.clone();
    trailing.push(0);
    assert!(is_codec_err(decode_state(&trailing, &budget)));

    let mut bad_magic = delta_raw.clone();
    bad_magic[0] ^= 0xff;
    assert!(is_codec_err(decode_delta(&bad_magic, &budget)));

    let mut future_ver = state_raw.clone();
    future_ver[4..6].copy_from_slice(&(ARMOR_CODEC_VERSION + 1).to_le_bytes());
    assert!(is_codec_err(decode_state(&future_ver, &budget)));

    let mut bad_flag = delta_raw.clone();
    bad_flag[6] |= 0b1000_0000;
    assert!(is_codec_err(decode_delta(&bad_flag, &budget)));

    let mut huge = delta_raw[..23].to_vec();
    huge[15..19].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(is_codec_err(decode_delta(&huge, &budget)));

    let bad_deltas = [
        ArmorDelta {
            rev: 1,
            is_full: false,
            cells: vec![],
            seams: vec![
                seam_entry(3, 10, false, None),
                seam_entry(3, 20, false, None),
            ],
        },
        ArmorDelta {
            rev: 1,
            is_full: false,
            cells: vec![],
            seams: vec![seam_entry(u32::MAX, 10, false, None)],
        },
        ArmorDelta {
            rev: 1,
            is_full: false,
            cells: vec![([0, 0, 0], cell_dmg(1, 1, [f32::NAN, 0.0, 0.0]))],
            seams: vec![],
        },
        ArmorDelta {
            rev: 1,
            is_full: false,
            cells: vec![],
            seams: vec![seam_entry(1, 0, false, Some(1.5))],
        },
        ArmorDelta {
            rev: 1,
            is_full: false,
            cells: vec![
                ([2, 0, 0], cell_dmg(1, 0, [0.0; 3])),
                ([1, 0, 0], cell_dmg(1, 0, [0.0; 3])),
            ],
            seams: vec![],
        },
    ];
    for d in &bad_deltas {
        assert!(is_codec_err(decode_delta(&encode_delta(d), &budget)));
    }
    let tiny = ArmorBudgetConfig {
        max_codec_entries: 2,
        ..budget
    };
    assert!(is_codec_err(decode_state(&state_raw, &tiny)));

    // 重复 pending_unzip 与越界 strip_id 均返回 Err
    let mut dup_unzip = state_raw.clone();
    let n = dup_unzip.len();
    let prev_id = dup_unzip[n - 8..n - 4].to_vec();
    dup_unzip[n - 4..n].copy_from_slice(&prev_id);
    assert!(is_codec_err(decode_state(&dup_unzip, &budget)));

    let mut oob_strip = state_raw.clone();
    oob_strip[n - 12..n - 8].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(is_codec_err(decode_state(&oob_strip, &budget)));
}
