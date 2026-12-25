//! 跃迁门纯规则验收：分段装配、燃料校验、电网档位门槛、推进步长无关性、幂等激活与存读档。

use mw_endgame::endgame_cls_reward::{Medal, Medals};
use mw_endgame::warp_gate::{
    WarpGateBlocked, WarpGatePhase, WarpGateSaved, WarpGateState, WarpSegment, WARP_CHARGE_MS,
    WARP_FUEL_REQUIRED, WARP_POWER_PER_S, WARP_POWER_TIER,
};

fn full_segments(gate: &mut WarpGateState) {
    for seg in WarpSegment::ALL {
        assert!(gate.install_segment(seg));
        assert!(!gate.install_segment(seg), "重复安装应幂等返回 false");
    }
}

#[test]
fn segments_fuel_and_power_tier_gate_activation() {
    let mut gate = WarpGateState::new();
    assert_eq!(gate.phase(), WarpGatePhase::Assembling);
    assert_eq!(gate.missing_segments(), WarpSegment::ALL.to_vec());
    assert_eq!(
        gate.blocked(WARP_POWER_TIER, true),
        Some(WarpGateBlocked::MissingSegments(0b1111))
    );
    assert_eq!(gate.power_demand(WARP_POWER_TIER), 0);

    full_segments(&mut gate);
    assert_eq!(gate.segments_installed(), 4);
    assert_eq!(
        gate.blocked(WARP_POWER_TIER, true),
        Some(WarpGateBlocked::Fuel {
            missing: WARP_FUEL_REQUIRED
        })
    );

    gate.add_fuel(WARP_FUEL_REQUIRED - 1);
    assert_eq!(
        gate.blocked(WARP_POWER_TIER, true),
        Some(WarpGateBlocked::Fuel { missing: 1 })
    );
    gate.add_fuel(1);
    assert_eq!(gate.phase(), WarpGatePhase::Ready);
    assert_eq!(
        gate.blocked(WARP_POWER_TIER - 1, true),
        Some(WarpGateBlocked::PowerTier {
            need: WARP_POWER_TIER,
            have: WARP_POWER_TIER - 1,
        })
    );
    assert_eq!(gate.power_demand(WARP_POWER_TIER - 1), 0);
    assert_eq!(gate.power_demand(WARP_POWER_TIER), WARP_POWER_PER_S);
    assert_eq!(
        gate.blocked(WARP_POWER_TIER, false),
        Some(WarpGateBlocked::Unpowered)
    );
    assert!(!gate.advance(1_000, 5_000, WARP_POWER_TIER, false));
    assert_eq!(gate.charge_ms(), 0);
}

#[test]
fn charging_is_subdivision_invariant_and_activation_is_idempotent() {
    let mut single = WarpGateState::new();
    let mut stepped = WarpGateState::new();
    full_segments(&mut single);
    full_segments(&mut stepped);
    single.add_fuel(WARP_FUEL_REQUIRED + 3);
    stepped.add_fuel(WARP_FUEL_REQUIRED + 3);

    // 一次推进 vs 分 10 次推进（含断电暂停）。
    assert!(single.advance(WARP_CHARGE_MS, WARP_CHARGE_MS, WARP_POWER_TIER, true));
    let mut t = 0u64;
    for i in 0..9 {
        t += 1_000;
        assert!(!stepped.advance(t, 1_000, WARP_POWER_TIER, true));
        if i == 4 {
            assert!(!stepped.advance(t + 5_000, 5_000, WARP_POWER_TIER, false));
            assert_eq!(stepped.charge_ms(), 5_000);
        }
    }
    assert_eq!(
        stepped.phase(),
        WarpGatePhase::Charging { progress_ms: 9_000 }
    );
    assert!(stepped.advance(WARP_CHARGE_MS, 1_000, WARP_POWER_TIER, true));
    assert_eq!(single, stepped);
    assert_eq!(stepped.fuel(), 3);
    assert_eq!(stepped.activated_at_ms(), Some(WARP_CHARGE_MS));
    assert_eq!(stepped.power_demand(WARP_POWER_TIER), 0);
    // 重复推进幂等，不会再次触发或扣燃料。
    assert!(!stepped.advance(99_000, 5_000, WARP_POWER_TIER, true));
    assert_eq!(stepped.fuel(), 3);
    assert_eq!(stepped.activated_at_ms(), Some(WARP_CHARGE_MS));

    let mut medals = Medals::new();
    assert_eq!(medals.observe_warp_gate(&stepped), Some(Medal::WarpGate));
    assert_eq!(medals.observe_warp_gate(&stepped), None);
    let mask = medals.mask();
    let mut restored = Medals::new();
    restored.load_mask(mask).unwrap();
    assert_eq!(restored, medals);
    assert!(restored.load_mask(1 << 15).is_err());
}

#[test]
fn save_and_load_rejects_invalid_state_and_round_trips() {
    let mut gate = WarpGateState::new();
    gate.install_segment(WarpSegment::Structure);
    gate.install_segment(WarpSegment::Control);
    gate.add_fuel(12);
    let saved = gate.save();
    let mut loaded = WarpGateState::new();
    loaded.load(saved).unwrap();
    assert_eq!(loaded, gate);
    assert!(loaded
        .load(WarpGateSaved {
            segments_mask: 0b1_0000,
            ..saved
        })
        .is_err());
    assert!(loaded
        .load(WarpGateSaved {
            charge_ms: WARP_CHARGE_MS + 1,
            ..saved
        })
        .is_err());
}
