//! 炽隙维度 1:8 传送门、重生锚、磁石绑定、以物易物与浮翼块孵化的集成测试。

use mw_world::{
    barter_total_weight, draw_barter_reward, draw_from_table, find_nearest_portal,
    is_barter_clan_neutral, portal_search_radius, scale_portal_horizontal,
    scale_portal_pos_saturating, AnchorChargeOutcome, AnchorUseOutcome, ArmorSlots, BarterEntry,
    BarterItem, BlockPos, CompassReading, Coord, FloatwingHatchState, FloatwingStage,
    FloatwingStepOutcome, LodestoneBinding, PortalCoordError, RespawnAnchorState, TravelDimension,
    BARTER_TABLE, FLOATWING_STAGE_DURATION_TICKS, FLOATWING_TOTAL_HATCH_TICKS, HORIZONTAL_LIMIT,
    PORTAL_SEARCH_RADIUS_CINDER, PORTAL_SEARCH_RADIUS_OVERWORLD, RESPAWN_ANCHOR_EXPLOSION_POWER,
    RESPAWN_ANCHOR_MAX_CHARGE,
};

const fn pos(x: Coord, y: Coord, z: Coord) -> BlockPos {
    BlockPos::new(x, y, z)
}

#[test]
fn portal_scale_negative_and_overflow() {
    assert_eq!(
        scale_portal_horizontal(
            TravelDimension::Overworld,
            TravelDimension::CinderRift,
            800,
            -1
        ),
        Ok((100, -1))
    );
    assert_eq!(
        scale_portal_horizontal(
            TravelDimension::Overworld,
            TravelDimension::CinderRift,
            -8,
            -9
        ),
        Ok((-1, -2))
    );
    assert_eq!(
        scale_portal_horizontal(
            TravelDimension::CinderRift,
            TravelDimension::Overworld,
            100,
            -12
        ),
        Ok((800, -96))
    );
    assert_eq!(
        scale_portal_horizontal(
            TravelDimension::CinderRift,
            TravelDimension::Overworld,
            Coord::MAX / 4,
            0
        ),
        Err(PortalCoordError::Overflow)
    );
    assert_eq!(
        scale_portal_horizontal(
            TravelDimension::Overworld,
            TravelDimension::Other(1),
            16,
            16
        ),
        Err(PortalCoordError::UnsupportedDimension)
    );

    let clamped = scale_portal_pos_saturating(
        TravelDimension::CinderRift,
        TravelDimension::Overworld,
        pos(HORIZONTAL_LIMIT, 64, -HORIZONTAL_LIMIT),
    );
    assert_eq!(clamped, Some(pos(HORIZONTAL_LIMIT, 64, -HORIZONTAL_LIMIT)));
    assert_eq!(
        scale_portal_pos_saturating(
            TravelDimension::CinderRift,
            TravelDimension::Other(2),
            pos(0, 0, 0)
        ),
        None
    );
}

#[test]
fn portal_nearest_uses_wide_math_and_tie_breaks() {
    assert_eq!(
        portal_search_radius(TravelDimension::CinderRift),
        PORTAL_SEARCH_RADIUS_CINDER
    );
    assert_eq!(
        portal_search_radius(TravelDimension::Overworld),
        PORTAL_SEARCH_RADIUS_OVERWORLD
    );

    let base_x: Coord = 1_000_000_000_000;
    let target = pos(base_x, 64, -base_x);
    let candidates = [
        pos(base_x + 20, 64, -base_x), // 超出半径 16
        pos(base_x + 3, 64, -base_x + 4),
        pos(base_x - 3, 64, -base_x - 4), // 与上者等距，字典序更小
        pos(base_x + 5, 70, -base_x + 5),
    ];
    assert_eq!(
        find_nearest_portal(target, &candidates, PORTAL_SEARCH_RADIUS_CINDER),
        Some(pos(base_x - 3, 64, -base_x - 4))
    );
    assert_eq!(find_nearest_portal(target, &candidates, -1), None);

    let far = pos(Coord::MAX - 5, Coord::MAX - 10, Coord::MIN + 5);
    let far_cand = [pos(Coord::MAX - 2, Coord::MIN + 1, Coord::MIN + 9)];
    assert_eq!(find_nearest_portal(far, &far_cand, 16), Some(far_cand[0]));
}

#[test]
fn respawn_anchor_charge_comparator_and_explode() {
    let mut anchor = RespawnAnchorState::new();
    let expected_signals = [0u8, 3, 7, 11, 15];
    assert_eq!(anchor.comparator_signal(), expected_signals[0]);
    assert_eq!(
        anchor.interact(TravelDimension::CinderRift),
        AnchorUseOutcome::NeedsCharge
    );

    for step in 1..=RESPAWN_ANCHOR_MAX_CHARGE {
        assert_eq!(
            anchor.add_glow_charge(),
            AnchorChargeOutcome::Charged { new_charge: step }
        );
        assert_eq!(anchor.charge(), step);
        assert_eq!(
            anchor.comparator_signal(),
            expected_signals[usize::from(step)]
        );
    }
    assert_eq!(anchor.add_glow_charge(), AnchorChargeOutcome::AlreadyFull);
    assert_eq!(RespawnAnchorState::with_charge(5), None);

    assert_eq!(
        anchor.interact(TravelDimension::CinderRift),
        AnchorUseOutcome::SpawnSet { charge: 4 }
    );
    assert_eq!(anchor.consume_on_respawn(), Some(3));
    assert_eq!(anchor.comparator_signal(), 11);

    assert_eq!(
        anchor.interact(TravelDimension::Overworld),
        AnchorUseOutcome::Explode {
            power: RESPAWN_ANCHOR_EXPLOSION_POWER
        }
    );
    assert_eq!(anchor.charge(), 0);
    assert_eq!(anchor.consume_on_respawn(), None);
}

#[test]
fn lodestone_cross_dimension_and_extreme_coords() {
    let binding = LodestoneBinding::new(
        TravelDimension::CinderRift,
        pos(Coord::MAX - 10, 80, Coord::MIN + 10),
    );
    assert_eq!(
        binding.evaluate(TravelDimension::Overworld, pos(0, 64, 0), true),
        CompassReading::DimensionMismatch
    );
    assert_eq!(
        binding.evaluate(TravelDimension::CinderRift, pos(0, 64, 0), false),
        CompassReading::TargetLost
    );

    let local = LodestoneBinding::new(TravelDimension::Overworld, pos(12, 64, -8));
    assert_eq!(
        local.evaluate(TravelDimension::Overworld, pos(9, 64, -4), true),
        CompassReading::Pointing {
            dx: 3,
            dz: -4,
            distance_sq: 25
        }
    );

    let extreme = binding.evaluate(
        TravelDimension::CinderRift,
        pos(Coord::MIN + 10, 80, Coord::MAX - 10),
        true,
    );
    assert!(matches!(extreme, CompassReading::Pointing { .. }));
}

#[test]
fn barter_neutrality_and_deterministic_distribution() {
    let none = ArmorSlots::default();
    assert!(!is_barter_clan_neutral(none, false));

    let boots = ArmorSlots {
        feet_gold: true,
        ..ArmorSlots::default()
    };
    assert!(is_barter_clan_neutral(boots, false));
    assert!(!is_barter_clan_neutral(boots, true));

    assert_eq!(barter_total_weight(BARTER_TABLE), 120);
    assert_eq!(draw_from_table(&[], 42, 0), None);
    let zero_table = [BarterEntry {
        item: BarterItem::Thread,
        weight: 0,
        min_count: 1,
        max_count: 1,
    }];
    assert_eq!(draw_from_table(&zero_table, 42, 0), None);

    let mut seen_pearl = 0u32;
    let mut seen_potion = 0u32;
    let mut seen_rift = 0u32;
    for roll in 0..2_400u64 {
        let a = draw_barter_reward(0xC1D3_0001, roll);
        let b = draw_barter_reward(0xC1D3_0001, roll);
        assert_eq!(a, b);
        let entry = BARTER_TABLE.iter().find(|e| e.item == a.item).unwrap();
        assert!(a.count >= entry.min_count && a.count <= entry.max_count);
        match a.item {
            BarterItem::WarpPearl => seen_pearl += 1,
            BarterItem::FireResistPotion => seen_potion += 1,
            BarterItem::RiftStone => seen_rift += 1,
            _ => {}
        }
    }
    assert!(seen_pearl > 100 && seen_potion > 50 && seen_rift > 200);
}

#[test]
fn floatwing_rehydration_is_step_size_invariant() {
    let mut fast = FloatwingHatchState::new();
    let mut stepped = FloatwingHatchState::new();

    assert_eq!(
        fast.step(true, FLOATWING_STAGE_DURATION_TICKS),
        FloatwingStepOutcome::StageChanged {
            from: FloatwingStage::Dry,
            to: FloatwingStage::Damp,
        }
    );
    for _ in 0..40 {
        stepped.step(true, FLOATWING_STAGE_DURATION_TICKS / 40);
    }
    assert_eq!(fast, stepped);

    // 脱水会回退到干涸态
    assert_eq!(
        fast.step(false, 1),
        FloatwingStepOutcome::StageChanged {
            from: FloatwingStage::Damp,
            to: FloatwingStage::Dry,
        }
    );

    assert_eq!(
        stepped.step(true, FLOATWING_TOTAL_HATCH_TICKS),
        FloatwingStepOutcome::Hatched
    );
    assert_eq!(stepped.stage(), FloatwingStage::Hatched);
    assert_eq!(
        stepped.step(false, 10_000),
        FloatwingStepOutcome::AlreadyHatched
    );
    assert_eq!(stepped.stage(), FloatwingStage::Hatched);
}
