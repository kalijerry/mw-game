//! 反应堆安全联锁、增殖循环、乏燃料水池、干式贮存、废料管线与编解码接线集成测试。
//! 全部预期值按模块规则独立推导；不依赖时钟、多线程、文件系统或网络 I/O。

use mw_reactor::basin::{Basin, BASIN_SLOTS, COOL_MS};
use mw_reactor::breeder::{Controls, Cycle};
use mw_reactor::dry_store::{DryStore, LIFE_MS, STORE_SLOTS, STRONG};
use mw_reactor::fission::{Lines, SHELL_CAPACITY_MHEAT};
use mw_reactor::power_fission_core::SPENT_ID;
use mw_reactor::power_fusion::FEED_IDS;
use mw_reactor::{control_safety::*, waste_pipeline::*, DecodeError};
use std::collections::BTreeMap;

/// 64 位世界格子坐标（本 crate 不依赖 `mw-core`，局部沿用 64 位整数约定）。
type Coord = i64;
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct SiteCoord(Coord, Coord);

fn nominal() -> SafetyInputs {
    let d = DEFAULT_THRESHOLDS;
    SafetyInputs {
        coolant_ml: d.min_coolant_ml,
        temp_mheat: d.warn_temp_mheat - 1,
        waste_used_slots: d.max_waste_slots - 1,
        current_burnup_pct: 0,
    }
}

fn check_framing<T>(valid: &[u8], dec: impl Fn(&[u8]) -> Result<T, DecodeError>) {
    assert!(dec(valid).is_ok());
    for len in 0..valid.len() {
        assert_eq!(dec(&valid[..len]).err(), Some(DecodeError::Truncated));
    }
    let bad_tag = valid[1].wrapping_add(1);
    for (idx, val, err) in [
        (0, 2, DecodeError::Version),
        (1, bad_tag, DecodeError::Invalid),
    ] {
        let mut bad = valid.to_vec();
        bad[idx] = val;
        assert_eq!(dec(&bad).err(), Some(err));
    }
    let mut extra = valid.to_vec();
    extra.push(0);
    assert_eq!(dec(&extra).err(), Some(DecodeError::Trailing));
}

fn patch_word(base: &[u8], off: usize, val: u64) -> Vec<u8> {
    let mut v = base.to_vec();
    v[off..off + 8].copy_from_slice(&val.to_le_bytes());
    v
}

fn drain(b: &mut Basin, s: &mut DryStore, dt: u64, budget: u64) -> (u64, u64) {
    let water = b.advance(dt, budget);
    let moved = s.put(b.cooled().min(s.free()));
    assert_eq!(b.take(moved), moved);
    s.advance(dt);
    (water, s.take(STORE_SLOTS))
}

#[test]
fn safety_trip_priority_burnup_warning_and_reset_boundaries() {
    let d = DEFAULT_THRESHOLDS;
    assert_eq!(d.scram_temp_mheat, SHELL_CAPACITY_MHEAT * 4 / 5);
    assert_eq!(d.scram_temp_mheat, Lines::for_plates(0).stop / 24);
    let mut c = SafetyController::new(RodControl::new(20, 60).unwrap(), d);
    let r = c.evaluate(SafetyInputs {
        coolant_ml: d.min_coolant_ml - 1,
        temp_mheat: d.scram_temp_mheat,
        waste_used_slots: d.max_waste_slots,
        current_burnup_pct: 80,
    });
    assert_eq!(r.alarm, SafetyAlarm::Scram(ScramReason::LowCoolant));
    assert!(r.low_coolant && r.over_temp && r.waste_full && r.burnup_target_reached);
    assert_eq!(r.applied_insertion_pct, 100);
    assert_eq!(r.effective_output_permille, 0);

    let warn = SafetyInputs {
        temp_mheat: d.warn_temp_mheat,
        ..nominal()
    };
    assert_eq!(
        c.reset(nominal(), 101),
        Err(SafetyError::PercentageOutOfRange)
    );
    assert_eq!(c.reset(warn, 10), Err(SafetyError::UnsafeToReset));
    assert!(c.is_scrammed());
    c.reset(nominal(), 30).unwrap();
    assert!(!c.is_scrammed() && c.rod.insertion_pct == 30);

    let rw = c.evaluate(SafetyInputs {
        current_burnup_pct: 60,
        ..warn
    });
    assert!(!rw.scrammed && rw.burnup_target_reached);
    assert_eq!(rw.alarm, SafetyAlarm::WarningHighTemp);
    assert_eq!(rw.applied_insertion_pct, 100);
    assert_eq!(rw.effective_output_permille, 0);

    let rh = c.evaluate(SafetyInputs {
        temp_mheat: d.scram_temp_mheat,
        waste_used_slots: d.max_waste_slots,
        ..nominal()
    });
    assert_eq!(rh.alarm, SafetyAlarm::Scram(ScramReason::OverTemperature));
}

#[test]
fn basin_to_dry_store_handoff_conservation_and_step_determinism() {
    let run = |steps: &[u64], reload: bool| {
        let (mut b, mut s) = (Basin::default(), DryStore::default());
        let (total, mut put, mut taken, mut water) = (24u64, 0u64, 0u64, 0u64);
        for &dt in steps {
            if put < total {
                put += b.put((total - put).min(4));
            }
            let (w, t) = drain(&mut b, &mut s, dt, (dt / 10).saturating_mul(16).max(1));
            water += w;
            taken += t;
            if reload {
                b = Basin::decode(&b.encode()).unwrap();
                s = DryStore::decode(&s.encode()).unwrap();
            }
            assert_eq!(b.hot() + b.cooled() + s.warm() + s.aged() + taken, put);
        }
        for _ in 0..8 {
            let (w, t) = drain(&mut b, &mut s, LIFE_MS, u64::MAX);
            water += w;
            taken += t;
        }
        assert_eq!((b.hot(), b.cooled(), s.warm(), s.aged()), (0, 0, 0, 0));
        assert_eq!(taken, total);
        water
    };
    let coarse = [4_000_000u64; 6];
    let split: Vec<u64> = coarse.iter().flat_map(|&x| [x / 2, x / 2]).collect();
    assert_eq!(
        (run(&coarse, false), run(&split, true)),
        (24 * COOL_MS, 24 * COOL_MS)
    );

    let mut s = DryStore::default();
    assert_eq!(s.put(1), 1);
    s.advance(LIFE_MS / 2);
    assert_eq!(s.put(2), 2);
    assert_eq!(s.power(), 2 * STRONG + STRONG / 2);
}

#[test]
fn breeder_cycle_interlocks_drive_clamp_and_pellet_overlap() {
    let mut c = Cycle::default();
    assert!(!c.load(0) && !c.load(4) && c.salt_needed() == Some(4));
    assert!(c.load(2) && c.insert_pellet());
    assert_eq!((c.power(99), c.power(3), c.blocked()), (54, 54, false));

    let fast = Controls {
        drive: 99,
        ..Default::default()
    };
    let mut clone = Cycle::decode(&c.encode()).unwrap();
    for _ in 0..150 {
        c.tick(fast);
        clone.tick(Controls { drive: 3, ..fast });
        clone = Cycle::decode(&clone.encode()).unwrap();
    }
    assert_eq!(c, clone);
    assert_eq!(c.due(), [1, 1, 2, 0]);
    assert!(c.blocked() && !c.deliver(4, 1) && !c.deliver(2, 3));
    assert!(c.deliver(0, 1) && c.deliver(1, 1) && c.deliver(2, 2));
    assert!(c.blocked() && c.salt_needed().is_none());
    c.tick(Controls {
        process: true,
        ..fast
    });
    assert!(!c.blocked() && c.salt_needed() == Some(1));
}

#[test]
fn waste_pipeline_full_isolation_matrix_and_conversion_conservation() {
    use PipeError::*;
    use PipeKind::*;
    use SubstanceKind::*;
    let subs = [
        Water,
        Steam,
        Coolant,
        RadioactiveWaste,
        DepletedFuel,
        FusionFeedA,
        FusionFeedB,
        HotPlasma,
        CooledPlasma,
    ];
    for p in [Normal, InsulatedWaste] {
        assert_eq!(can_connect(p, p), Ok(()));
        for sub in subs {
            let want = match (p, is_waste_substance(sub)) {
                (InsulatedWaste, true) | (Normal, false) => Ok(()),
                (Normal, true) => Err(WasteOnNormalPipe),
                (InsulatedWaste, false) => Err(NonWasteOnInsulatedPipe),
            };
            assert_eq!(can_carry(p, sub), want);
        }
    }
    assert_eq!(
        can_connect(Normal, InsulatedWaste),
        Err(MixedConnectionRejected)
    );
    assert_ne!(
        error_text(WasteOnNormalPipe),
        error_text(NonWasteOnInsulatedPipe)
    );

    for e in WASTE_TO_FUSION_TABLE {
        for avail in [
            0,
            1,
            e.input_amount - 1,
            e.input_amount,
            e.input_amount * 3 + 1,
        ] {
            let b = convert_batch(e.input_id, avail).unwrap();
            assert_eq!(b.consumed_input + b.remainder_input, avail);
            assert_eq!(b.produced_output, b.batches * e.output_amount);
            assert_eq!(b.total_energy_cost_units, b.batches * e.energy_cost_units);
            assert_eq!(b.total_duration_ms, b.batches * e.duration_ms);
        }
    }
    let s1 = convert_batch(SPENT_ID, 3).unwrap();
    let s2 = convert_batch(ISOTOPE_PRECURSOR_ID, s1.produced_output).unwrap();
    let s3 = convert_batch(WASTE_LIQUID_ID, 999).unwrap();
    assert_eq!(s1.remainder_input, 1);
    assert_eq!(
        (s2.recipe.output_id, s3.recipe.output_id),
        (FEED_IDS[0], FEED_IDS[1])
    );
}

#[test]
fn codec_cross_tag_and_invariant_rejection() {
    let inv = Some(DecodeError::Invalid);
    let mut b = Basin::default();
    b.put(2);
    b.advance(500, u64::MAX);
    let bb = b.encode();
    check_framing(&bb, Basin::decode);
    assert_eq!(DryStore::decode(&bb).err(), inv);
    let mut s = DryStore::default();
    s.put(2);
    s.advance(500);
    let sb = s.encode();
    check_framing(&sb, DryStore::decode);
    assert_eq!(Basin::decode(&sb).err(), inv);
    let bd = |off, v| assert_eq!(Basin::decode(&patch_word(&bb, off, v)).err(), inv);
    let sd = |off, v| assert_eq!(DryStore::decode(&patch_word(&sb, off, v)).err(), inv);
    bd(2, BASIN_SLOTS + 1);
    bd(bb.len() - 8, COOL_MS - 600);
    sd(2, STORE_SLOTS + 1);
    sd(18, 0);
    let cb = Cycle::default().encode();
    check_framing(&cb, Cycle::decode);
    for (idx, val) in [(13, 2u8), (11, 1u8)] {
        let mut bad = cb.clone();
        bad[idx] = val;
        assert_eq!(Cycle::decode(&bad).err(), inv);
    }
}

#[test]
fn far_coord_sites_keep_distinct_safety_and_storage_ledgers() {
    let (a, b) = (
        SiteCoord(1 << 40, -(1 << 39)),
        SiteCoord((1 << 40) + 1, -(1 << 39)),
    );
    let c = SiteCoord(i64::MAX - 1, i64::MIN / 2);
    let mut sites = BTreeMap::new();
    for k in [a, b, c] {
        let ctrl = SafetyController::new(RodControl::new(0, 90).unwrap(), DEFAULT_THRESHOLDS);
        sites.insert(k, (ctrl, Basin::default()));
    }
    assert_eq!(sites.len(), 3);
    sites.get_mut(&a).unwrap().1.put(16);
    let used = sites[&a].1.hot();
    let inp = SafetyInputs {
        waste_used_slots: used,
        ..nominal()
    };
    assert_eq!(
        sites.get_mut(&a).unwrap().0.evaluate(inp).alarm,
        SafetyAlarm::Scram(ScramReason::WasteFull)
    );
    for k in [b, c] {
        let (ctrl, basin) = sites.get_mut(&k).unwrap();
        assert_eq!(ctrl.evaluate(nominal()).alarm, SafetyAlarm::Normal);
        assert_eq!(basin.hot(), 0);
    }
}
