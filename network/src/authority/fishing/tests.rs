//! 服务端钓鱼系统单元测试：开放水域/雨天/诱钓时机、海之眷顾权重、词条战利品编码、浮漂复制与保存恢复。

use super::loot::{build_catch_key, catch_notice};
use super::{Angling, Cast};
use mw_items::enchant::{decode_ench, ENCH_DATA_KEY};
use mw_sandbox::fishing::{
    roll_catch, tier_weights, BobberState, CatchRoll, Line, LootTier, ENCHANT_LUCK, ENCHANT_LURE,
};
use mw_session::PlayerId;
use mw_wire::{decode_bobber, encode_bobber, BobberWireState};
use mw_world::BlockPos;

#[test]
fn treasure_key_preserves_ench_v1_payload() {
    let catch = CatchRoll {
        tier: LootTier::Treasure,
        item: "fishing_rod",
        enchant: Some((ENCHANT_LURE, 3)),
    };
    let key = build_catch_key(catch).unwrap();
    assert_eq!(key.item, "fishing_rod");
    let (_, raw) = key
        .data
        .iter()
        .find(|(k, _)| k == ENCH_DATA_KEY)
        .expect("ench.v1 missing");
    let ench = decode_ench(raw).unwrap();
    assert_eq!(ench.level_of(ENCHANT_LURE), Some(3));
    assert!(catch_notice(catch).contains("宝藏"));
}

#[test]
fn replicated_bobbers_track_phase_and_round_trip_on_wire() {
    let mut angling = Angling::new(42, false);
    angling.start_cast(PlayerId(9), [0, 65_000, 0], [1_000, 0, 0], 1_000, (2, 3));
    let list = angling.replicated_bobbers();
    assert_eq!(list.len(), 1);
    let (owner, pos, payload) = list[0];
    assert_eq!(owner, 9);
    assert_eq!(payload.state, BobberWireState::Flying);
    let encoded = encode_bobber(&payload);
    assert_eq!(decode_bobber(&encoded), Some(payload));
    assert!(pos[0] > 0);

    let cast = angling.casts.get_mut(&9).unwrap();
    cast.water = Some(BlockPos::new(4, 62, 0));
    cast.phase = BobberState::Trail;
    cast.open_water = true;
    let payload2 = cast.wire_payload(9);
    assert_eq!(payload2.state, BobberWireState::Trail);
    assert!(payload2.open_water);
    let expected = *cast;
    assert_eq!(angling.cast_of(9), Some(expected));
}

#[test]
fn reroll_wait_honors_rain_and_lure_enchant() {
    let mut a = Angling::new(100, false);
    a.casts.insert(
        1,
        Cast {
            line: Line::new(0, 0),
            told: false,
            water: Some(BlockPos::new(0, 62, 0)),
            bobber_mm: [500, 62_900, 500],
            vel_mm_s: [0; 3],
            phase: BobberState::Floating,
            cast_ms: 0,
            trail_seed: 0,
            open_water: true,
            lure: 0,
            luck: 0,
        },
    );
    a.reroll_wait(1, 5_000, false);
    let clear_wait = a.cast_of(1).unwrap().line.bite_at_ms - 5_000;

    a.casts.get_mut(&1).unwrap().lure = 3;
    a.reroll_wait(1, 5_000, true);
    let boosted_wait = a.cast_of(1).unwrap().line.bite_at_ms - 5_000;
    assert!(boosted_wait < clear_wait);

    let w_clear = tier_weights(true, 0);
    let w_luck = tier_weights(true, 3);
    assert!(w_luck.treasure > w_clear.treasure);
    assert!(w_luck.junk < w_clear.junk);
    assert_eq!(tier_weights(false, 3).treasure, 0);

    // Non-open water never rolls treasure even with max luck.
    for s in 0..500u64 {
        assert_ne!(roll_catch(s, false, 3).tier, LootTier::Treasure);
    }
    let _ = ENCHANT_LUCK;
}
