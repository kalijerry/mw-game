//! S10 集成测试：稀疏侧车存档往返、未知版本保护、蓝图纯净性、权威增量同步与幂等性。
mod common;
use common::{Yard, CAR};
use mw_armor::codec::ARMOR_CODEC_VERSION;
use mw_armor::{AnchorId, ArmorBudgetConfig, ArmorState, CellDamage, SeamId, StripAxis};
use mw_fleet::{
    apply_armor_delta, armor_cell_input, armor_domain_raw_size, armor_material_for_block,
    decode_armor_domain, decode_note, encode_armor_domain, extract_armor, pack_armor_delta,
    strip_orientation_from_def, unpack_armor_delta, ArmorDomain, ArmorSyncTracker, Fleet, Heading,
    Playback, SpaceKey, Spaces, Tune, VehicleFrame, ARMOR_DOMAIN_VERSION,
    MINIMAL_ARMOR_DOMAIN_BYTES,
};
use mw_physics::PhysicsRegistryBuilder;
use mw_world::BlockRegistry;
use std::collections::BTreeSet;

fn make_damaged_state() -> ArmorState {
    let mut st = ArmorState::new();
    st.set_cell_damage(
        [1, 0, -2],
        CellDamage {
            dent_q: -320,
            strain_q: 185,
            normal_offset: [0.0, 0.96, 0.28],
        },
    );
    st.set_seam_damage_q(SeamId(2), 420);
    st.mark_seam_severed(SeamId(5));
    st.set_seam_efficiency_override(SeamId(2), Some(0.55));
    st.insert_patch_anchor(SeamId(5), AnchorId(7));
    st.advance_rev();
    st
}

#[test]
fn intact_vehicle_has_minimal_save_header_and_zero_delta_frames() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    let key = y.launch(core, Heading::North).unwrap();
    let budget = ArmorBudgetConfig::default();

    assert!(y.fleet.take_armor_delta(key).is_none());
    assert!(y.fleet.armor_full_snapshot(key).is_none());
    assert!(y
        .fleet
        .collect_armor_deltas(&[key], &BTreeSet::from([key]))
        .is_empty());

    y.fleet.write_notes(&mut y.spaces);
    let note = decode_note(y.spaces.get(key).unwrap().note())
        .unwrap()
        .unwrap();
    assert_eq!(
        armor_domain_raw_size(&note.extensions),
        Some(MINIMAL_ARMOR_DOMAIN_BYTES)
    );
    let ArmorDomain::Known(st) = note.armor(&budget).unwrap() else {
        panic!("期望完好 Known 状态");
    };
    assert!(st.is_clean());
}

#[test]
fn damaged_vehicle_save_roundtrip_and_blueprint_stays_clean() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    let key = y.launch(core, Heading::North).unwrap();
    let budget = ArmorBudgetConfig::default();
    let expected = make_damaged_state();
    *y.fleet.armor_state_mut(key).unwrap() = expected.clone();

    y.fleet.write_notes_at(&mut y.spaces, 500, "base:overworld");
    let note = decode_note(y.spaces.get(key).unwrap().note())
        .unwrap()
        .unwrap();
    let ArmorDomain::Known(decoded) = note.armor(&budget).unwrap() else {
        panic!("期望 Known 状态");
    };
    assert_eq!(decoded.cells(), expected.cells());
    assert_eq!(decoded.seam_damages(), expected.seam_damages());
    assert_eq!(decoded.severed_seams(), expected.severed_seams());
    assert_eq!(decoded.patch_anchors(), expected.patch_anchors());
    assert_eq!(decoded.seam_efficiency_override(SeamId(2)), Some(0.55));
    assert_eq!(decoded.rev(), expected.rev());

    let mut restored = Fleet::new(Tune::default());
    assert!(restored.restore(&y.spaces, &y.catalog).is_empty());
    let got = restored.armor_state(key).expect("restored armor state");
    assert_eq!(got.cells(), expected.cells());
    assert_eq!(got.severed_seams(), expected.severed_seams());
    assert_eq!(got.seam_damages(), expected.seam_damages());
    assert_eq!(got.patch_anchors(), expected.patch_anchors());

    let mut fresh = Yard::new();
    let fresh_core = fresh.car(CAR);
    let fresh_key = fresh.launch(fresh_core, Heading::North).unwrap();
    assert!(fresh
        .fleet
        .armor_state(fresh_key)
        .is_none_or(ArmorState::is_clean));
    assert!(fresh.fleet.take_armor_delta(fresh_key).is_none());
}

#[test]
fn unknown_domain_and_codec_versions_are_preserved_verbatim() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    let key = y.launch(core, Heading::North).unwrap();
    let budget = ArmorBudgetConfig::default();

    let mut future_domain = 99u16.to_le_bytes().to_vec();
    future_domain.extend_from_slice(b"FUTURE_ARMOR_PAYLOAD_V99");
    assert_eq!(
        decode_armor_domain(&future_domain, &budget).unwrap(),
        ArmorDomain::Unknown {
            version: 99,
            raw: future_domain.clone(),
        }
    );

    let mut future_codec = ARMOR_DOMAIN_VERSION.to_le_bytes().to_vec();
    future_codec.extend_from_slice(b"MWAS");
    future_codec.extend_from_slice(&77u16.to_le_bytes());
    future_codec.extend_from_slice(b"\x01\x00\x00\x00\x00\x00\x00\x00\x00TAIL");
    assert_ne!(77u16, ARMOR_CODEC_VERSION);
    assert_eq!(
        decode_armor_domain(&future_codec, &budget).unwrap(),
        ArmorDomain::Unknown {
            version: 77,
            raw: future_codec.clone(),
        }
    );

    let mut ext = b"mw:armor\0".to_vec();
    ext.extend_from_slice(&(future_domain.len() as u32).to_le_bytes());
    ext.extend_from_slice(&future_domain);
    assert!(matches!(
        extract_armor(&ext, &budget).unwrap(),
        ArmorDomain::Unknown { version: 99, .. }
    ));
    let sample = encode_armor_domain(&make_damaged_state());
    assert!(matches!(
        decode_armor_domain(&sample, &budget).unwrap(),
        ArmorDomain::Known(_)
    ));

    y.fleet.write_notes(&mut y.spaces);
    let note_bytes = y.spaces.get(key).unwrap().note().to_vec();
    let tag = b"mw:armor\0";
    let at = note_bytes
        .windows(tag.len())
        .position(|w| w == tag)
        .unwrap();
    let mut patched = note_bytes[..at].to_vec();
    let old_len = u32::from_le_bytes(
        note_bytes[at + tag.len()..at + tag.len() + 4]
            .try_into()
            .unwrap(),
    ) as usize;
    let body_delta = (future_codec.len() as isize) - (old_len as isize);
    assert_eq!(at + tag.len() + 4 + old_len, note_bytes.len());
    let old_ext_len = decode_note(&note_bytes).unwrap().unwrap().extensions.len();
    let ext_len_off = note_bytes.len() - old_ext_len - 4;
    let new_ext_len = (old_ext_len as isize + body_delta) as u32;
    patched[ext_len_off..ext_len_off + 4].copy_from_slice(&new_ext_len.to_le_bytes());
    patched.extend_from_slice(tag);
    patched.extend_from_slice(&(future_codec.len() as u32).to_le_bytes());
    patched.extend_from_slice(&future_codec);
    y.spaces.get_mut(key).unwrap().set_note(patched);

    let mut reloaded = Fleet::new(Tune::default());
    assert!(reloaded.restore(&y.spaces, &y.catalog).is_empty());
    assert_eq!(
        reloaded.armor_unknown_domain(key),
        Some(future_codec.as_slice())
    );
    reloaded.write_notes(&mut y.spaces);
    let after = decode_note(y.spaces.get(key).unwrap().note())
        .unwrap()
        .unwrap();
    assert_eq!(
        after.armor(&budget).unwrap(),
        ArmorDomain::Unknown {
            version: 77,
            raw: future_codec,
        }
    );
}

#[test]
fn delta_sync_handles_stalled_rev_idempotency_and_late_joiner() {
    let budget = ArmorBudgetConfig::default();
    let (mut server, mut tracker, mut client_a) = (
        ArmorState::new(),
        ArmorSyncTracker::new(),
        ArmorState::new(),
    );

    server.set_cell_damage(
        [1, 0, 0],
        CellDamage {
            dent_q: -100,
            strain_q: 40,
            normal_offset: [0.0, 0.99, 0.14],
        },
    );
    server.advance_rev();
    let d1 = tracker.poll_delta(&server).expect("first delta");
    assert!(!d1.is_full && apply_armor_delta(&mut client_a, &d1));
    assert_eq!(client_a.dent_q([1, 0, 0]), -100);

    // 模拟 rev-3693：不清空脏队列且 state.rev 停滞不变时继续加深同一格，绝不漏更。
    server.set_cell_damage(
        [1, 0, 0],
        CellDamage {
            dent_q: -260,
            strain_q: 110,
            normal_offset: [0.0, 0.94, 0.34],
        },
    );
    let d2 = tracker.poll_delta(&server).expect("deepened dent");
    assert!(d2.rev > d1.rev && apply_armor_delta(&mut client_a, &d2));
    assert_eq!(client_a.dent_q([1, 0, 0]), -260);
    assert!(!apply_armor_delta(&mut client_a, &d2));
    assert!(!apply_armor_delta(&mut client_a, &d1));

    // 后加入客户端 B 接收全量快照后无缝衔接后续增量流。
    let full = tracker.full_snapshot(&server).expect("full snapshot");
    let mut client_b = ArmorState::new();
    assert!(full.is_full && apply_armor_delta(&mut client_b, &full));
    assert_eq!(client_b.cells(), client_a.cells());

    server.mark_seam_severed(SeamId(4));
    let d3 = tracker.drain_delta(&mut server).expect("seam delta");
    assert!(server.dirty_cells().is_empty() && server.dirty_seams().is_empty());
    assert!(apply_armor_delta(&mut client_a, &d3));
    assert!(apply_armor_delta(&mut client_b, &d3));
    assert_eq!(client_a.cells(), client_b.cells());
    assert_eq!(client_a.severed_seams(), client_b.severed_seams());
    assert_eq!(
        unpack_armor_delta(&pack_armor_delta(SpaceKey(5), &d3), &budget).unwrap(),
        d3
    );
    assert!(tracker.drain_delta(&mut server).is_none());

    let (mut mirror_fleet, mut mirror_spaces) = (Fleet::new(Tune::default()), Spaces::new());
    let mut playback = Playback::default();
    let y = Yard::new();
    let frame = VehicleFrame {
        now_ms: 1000,
        armor_deltas: vec![
            pack_armor_delta(SpaceKey(9), &full),
            pack_armor_delta(SpaceKey(9), &d3),
        ],
        ..VehicleFrame::default()
    };
    playback.take(
        &mut mirror_fleet,
        &mut mirror_spaces,
        &y.catalog,
        &frame,
        &|n| y.registry.lookup(n),
    );
    let mirrored = mirror_fleet.armor_state(SpaceKey(9)).unwrap();
    assert_eq!(mirrored.cells(), client_b.cells());
    assert_eq!(mirrored.severed_seams(), client_b.severed_seams());
}

#[test]
fn physics_registry_resolves_armor_material_and_orientation() {
    let y = Yard::new();
    let physics = PhysicsRegistryBuilder::with_defaults().freeze().unwrap();
    let (mat_id, mat_def) =
        armor_material_for_block(&physics, "base:iron_block").expect("metal maps to armor");
    assert_eq!(mat_id.as_str(), "base:iron_block");
    assert_eq!(mat_def, mw_physics::ArmorMaterialDef::baseline_steel());
    let (fb_id, _) =
        armor_material_for_block(&physics, "base:copper_block").expect("heavy metal fallback");
    assert_eq!(fb_id.as_str(), "base:rolled_armor");
    assert!(armor_material_for_block(&physics, "base:water").is_none());

    let iron_id = y.id("base:iron_block");
    let def = y.registry.def(iron_id).unwrap();
    assert_eq!(
        strip_orientation_from_def(def, 0),
        (StripAxis::X, [0, 1, 0])
    );
    let input = armor_cell_input(&y.registry, iron_id, [0, 1, 0], &physics).unwrap();
    assert_eq!(input.material, mat_id);
    assert_eq!(input.armor_def, mat_def);
}
