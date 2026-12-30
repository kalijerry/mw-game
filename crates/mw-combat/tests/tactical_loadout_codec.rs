//! 特色兵器协同状态机快照编解码集成测试。

use mw_combat::tactical_loadout::{
    TacticalCooldowns, TacticalLoadout, TacticalSlot, WIND_LAUNCH_WINDOW_TICKS,
};
use mw_combat::tactical_loadout_codec::TACTICAL_CODEC_VERSION;
use mw_combat::{
    CrossbowChargeState, TridentState, CROSSBOW_FIREWORK_MAX_PIERCE, CROSSBOW_FIREWORK_MAX_STARS,
    FULL_PERMILLE, TRIDENT_LOYALTY_MAX_LEVEL,
};
use mw_coord::Coord;

#[test]
fn cooldowns_round_trip() {
    let mut cd = TacticalCooldowns::new();
    cd.set(TacticalSlot::Mace, 16);
    cd.set(TacticalSlot::WindCharge, 10);
    cd.set(TacticalSlot::Trident, 12);
    cd.set(TacticalSlot::Spear, 14);
    cd.set(TacticalSlot::IceBall, 8);
    cd.set(TacticalSlot::FireworkCrossbow, 10);
    cd.set(TacticalSlot::Totem, 200);

    let encoded = cd.encode();
    assert_eq!(encoded[0], TACTICAL_CODEC_VERSION);
    let decoded = TacticalCooldowns::decode(&encoded).expect("cooldowns decode");
    assert_eq!(decoded, cd);
}

#[test]
fn trident_state_variants_round_trip_with_far_coords() {
    let far_pos: [Coord; 3] = [-10_000_000_000, 64_000, 9_999_999_999];
    let cases = [
        TridentState::Idle,
        TridentState::Charging { ticks: 15 },
        TridentState::InFlight {
            underwater: true,
            elapsed_ticks: 42,
            distance_mm: 18_500,
        },
        TridentState::Landed {
            embedded_at_mm: far_pos,
        },
        TridentState::Returning {
            loyalty_level: TRIDENT_LOYALTY_MAX_LEVEL,
            progress_permille: FULL_PERMILLE,
        },
    ];
    for state in cases {
        let encoded = state.encode();
        let decoded = TridentState::decode(&encoded).expect("trident decode");
        assert_eq!(decoded, state);
    }
}

#[test]
fn crossbow_state_variants_round_trip() {
    let cases = [
        CrossbowChargeState::Unloaded,
        CrossbowChargeState::Charging { ticks: 24 },
        CrossbowChargeState::LoadedFirework {
            star_count: CROSSBOW_FIREWORK_MAX_STARS,
            pierce_level: CROSSBOW_FIREWORK_MAX_PIERCE,
            multishot: true,
        },
    ];
    for state in cases {
        let encoded = state.encode();
        let decoded = CrossbowChargeState::decode(&encoded).expect("crossbow decode");
        assert_eq!(decoded, state);
    }
}

#[test]
fn loadout_full_snapshot_round_trip() {
    let mut loadout = TacticalLoadout::new();
    loadout.cooldowns.set(TacticalSlot::Mace, 9);
    loadout.cooldowns.set(TacticalSlot::WindCharge, 5);
    loadout.cooldowns.set(TacticalSlot::IceBall, 3);
    loadout.trident_state = TridentState::Landed {
        embedded_at_mm: [1_000_000_000_000, -5_000, 2_000_000_000_000],
    };
    loadout.crossbow_state = CrossbowChargeState::LoadedFirework {
        star_count: 5,
        pierce_level: 2,
        multishot: true,
    };
    loadout.wind_launch_window_ticks = WIND_LAUNCH_WINDOW_TICKS;
    loadout.target_slow_ticks = 120;
    loadout.target_freeze_ticks = 80;

    let encoded = loadout.encode();
    let decoded = TacticalLoadout::decode(&encoded).expect("loadout decode");
    assert_eq!(decoded, loadout);
}

#[test]
fn reject_corrupt_and_out_of_range_snapshots() {
    let base = TacticalLoadout::new().encode();

    // 版本号错误
    let mut bad_ver = base.clone();
    bad_ver[0] = TACTICAL_CODEC_VERSION.wrapping_add(1);
    assert!(TacticalLoadout::decode(&bad_ver).is_err());

    // 截断
    assert!(TacticalLoadout::decode(&base[..base.len() - 1]).is_err());

    // 尾部多余字节
    let mut trailing = base.clone();
    trailing.push(0);
    assert!(TacticalLoadout::decode(&trailing).is_err());

    // 三叉戟非法标签与越界忠诚等级/进度
    assert!(TridentState::decode(&[TACTICAL_CODEC_VERSION, 99]).is_err());
    let mut bad_loyalty = TridentState::Returning {
        loyalty_level: 1,
        progress_permille: 100,
    }
    .encode();
    bad_loyalty[2] = TRIDENT_LOYALTY_MAX_LEVEL + 1;
    assert!(TridentState::decode(&bad_loyalty).is_err());

    let mut bad_progress = TridentState::Returning {
        loyalty_level: 1,
        progress_permille: 100,
    }
    .encode();
    let over = (FULL_PERMILLE + 1).to_le_bytes();
    bad_progress[3] = over[0];
    bad_progress[4] = over[1];
    assert!(TridentState::decode(&bad_progress).is_err());

    // 弩非法标志与越界星体/穿透
    let mut bad_flag = CrossbowChargeState::LoadedFirework {
        star_count: 1,
        pierce_level: 1,
        multishot: false,
    }
    .encode();
    bad_flag[4] = 2;
    assert!(CrossbowChargeState::decode(&bad_flag).is_err());

    let mut bad_stars = CrossbowChargeState::LoadedFirework {
        star_count: 1,
        pierce_level: 1,
        multishot: false,
    }
    .encode();
    bad_stars[2] = CROSSBOW_FIREWORK_MAX_STARS + 1;
    assert!(CrossbowChargeState::decode(&bad_stars).is_err());

    let mut bad_pierce = CrossbowChargeState::LoadedFirework {
        star_count: 1,
        pierce_level: 1,
        multishot: false,
    }
    .encode();
    bad_pierce[3] = CROSSBOW_FIREWORK_MAX_PIERCE + 1;
    assert!(CrossbowChargeState::decode(&bad_pierce).is_err());

    // 风弹窗口越界
    let mut over_window = TacticalLoadout::new();
    over_window.wind_launch_window_ticks = WIND_LAUNCH_WINDOW_TICKS + 1;
    assert!(TacticalLoadout::decode(&over_window.encode()).is_err());
}
