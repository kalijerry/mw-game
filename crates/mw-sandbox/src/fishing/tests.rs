//! 钓鱼规则、浮漂物理、开放水域判定与分层战利品表的单元测试。

use super::*;
use mw_world::BlockPos;
use std::collections::BTreeSet;

#[test]
fn a_bite_comes_after_a_wait_and_only_lasts_a_moment() {
    let c = Line::new(1234, 1_000);
    assert_eq!(c, Line::new(1234, 1_000));
    assert!((6_000..16_000).contains(&c.bite_at_ms));
    assert!(!c.biting(c.bite_at_ms - 1));
    assert!(c.in_trail(c.bite_at_ms - 1));
    assert!(!c.in_trail(c.trail_at_ms() - 1));
    assert!(c.biting(c.bite_at_ms));
    assert!(!c.biting(c.bite_at_ms + BITE_MS));
    assert!(c.missed(c.bite_at_ms + BITE_MS));
}

#[test]
fn rain_and_lure_shorten_wait_deterministically() {
    let (base_min, base_spread) = wait_window_ms(false, 0);
    let (rain_min, rain_spread) = wait_window_ms(true, 0);
    let (lure3_min, lure3_spread) = wait_window_ms(false, 3);
    let (both_min, both_spread) = wait_window_ms(true, 3);
    assert!(rain_min < base_min && rain_spread < base_spread);
    assert!(lure3_min < base_min && lure3_spread < base_spread);
    assert!(both_min >= WAIT_FLOOR_MS && both_spread >= WAIT_SPREAD_FLOOR_MS);
    let c0 = Line::new_with_mods(4_000, 0, false, 0);
    let c3 = Line::new_with_mods(4_000, 0, true, 3);
    assert!(c3.bite_at_ms < c0.bite_at_ms);
}

#[test]
fn cast_record_round_trips_and_rejects_bad_bytes() {
    let water = BlockPos::new(12, 63, -45);
    let line = Line::new(777, 2_000);
    let bytes = encode_cast(water, line, true);
    assert_eq!(decode_cast(&bytes).unwrap(), (water, line, true));
    assert!(decode_cast(&bytes[..bytes.len() - 1]).is_err());
    let mut bad_told = bytes.clone();
    *bad_told.last_mut().unwrap() = 2;
    assert!(decode_cast(&bad_told).is_err());
    let mut extra = bytes;
    extra.push(0);
    assert!(decode_cast(&extra).is_err());
}

#[test]
fn open_water_requires_5x4x5_open_sky_and_rejects_tiny_pool() {
    let origin = BlockPos::new(10, 62, -20);
    let pool = |p: BlockPos| {
        if (origin.x - 2..=origin.x + 2).contains(&p.x)
            && (origin.z - 2..=origin.z + 2).contains(&p.z)
            && (origin.y - 1..=origin.y).contains(&p.y)
        {
            Some("base:water")
        } else {
            Some("base:air")
        }
    };
    assert!(is_open_water(origin, pool, |_, _, _| true));
    assert!(!is_open_water(origin, pool, |_, _, _| false));

    let with_roof = |p: BlockPos| {
        if p == BlockPos::new(origin.x + 1, origin.y + 2, origin.z) {
            Some("base:stone")
        } else {
            pool(p)
        }
    };
    assert!(!is_open_water(origin, with_roof, |_, _, _| true));

    let tiny = |p: BlockPos| {
        if p == origin {
            Some("base:water")
        } else {
            Some("base:air")
        }
    };
    assert!(!is_open_water(origin, tiny, |_, _, _| true));
}

#[test]
fn loot_table_respects_open_water_luck_and_covers_all_entries() {
    let w0 = tier_weights(true, 0);
    let w3 = tier_weights(true, 3);
    assert!(w3.treasure > w0.treasure * 2);
    assert!(w3.junk * 2 < w0.junk);
    assert_eq!(tier_weights(false, 3).treasure, 0);

    let mut fish = BTreeSet::new();
    let mut treasure = BTreeSet::new();
    let mut junk = BTreeSet::new();
    for seed in 0..5_000u64 {
        assert_ne!(roll_catch(seed, false, 3).tier, LootTier::Treasure);
        let c = roll_catch(seed, true, 2);
        match c.tier {
            LootTier::Fish => {
                fish.insert(c.item);
            }
            LootTier::Treasure => {
                if matches!(c.item, "inscribed_scroll" | "bow" | "fishing_rod") {
                    assert!(c.enchant.is_some(), "{} should carry an enchant", c.item);
                }
                treasure.insert(c.item);
            }
            LootTier::Junk => {
                junk.insert(c.item);
            }
        }
    }
    assert_eq!(fish.len(), 4);
    assert_eq!(treasure.len(), 6);
    assert_eq!(junk.len(), 7);
}

#[test]
fn bobber_arc_hits_water_converges_trail_and_keeps_far_coords() {
    let far = 99_900_000_000i64;
    let mut b = launch_bobber([far, 65_500, -far], [1_000, 200, 0], 100, 42);
    let mut landed = false;
    for _ in 0..60 {
        let (pos, vel, hit) = step_bobber(
            b.pos_mm,
            b.vel_mm_s,
            50,
            |p| p.y <= 62 && p.x > far / 1_000,
            |_| false,
        );
        b.pos_mm = pos;
        b.vel_mm_s = vel;
        if let BobberHit::Water(cell) = hit {
            b.water = Some(cell);
            b.state = BobberState::Floating;
            landed = true;
            break;
        }
    }
    assert!(landed);
    assert!(b.water.unwrap().x > far / 1_000);
    assert_eq!(trail_point_mm(b.pos_mm, b.trail_seed, 1_000), b.pos_mm);
    let line = catenary_line_mm([far, 65_500, -far], b.pos_mm, 8);
    assert_eq!(line.len(), 9);
    assert_eq!(line[0], [far, 65_500, -far]);
    assert_eq!(line[8], b.pos_mm);
    assert!(line[4][1] < (65_500 + b.pos_mm[1]) / 2);
}
