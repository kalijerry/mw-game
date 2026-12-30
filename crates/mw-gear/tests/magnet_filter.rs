//! 可开关随身磁铁过滤与满包停吸规则验收测试。

use mw_coord::Coord;
use mw_gear::magic_body_augment_slots::MAGNET_RADIUS;
use mw_gear::tools_accessory_slots::magnet::{
    plan_magnet_pulls_with_radius, BagRoom, MagnetDrop, MagnetFilterMode, MagnetPolicy,
    PullSkipReason,
};
use mw_gear::tools_accessory_slots::{trinket, Loadout};

fn loadout_with_magnet(tier: u8) -> Loadout {
    let mut loadout = Loadout::default();
    loadout
        .equip(trinket(&format!("base:trinket_magnet_ring_{tier}")).unwrap())
        .unwrap();
    loadout
}

fn drop_at<'a>(pos: (Coord, Coord, Coord), item_id: &'a str, count: u32) -> MagnetDrop<'a> {
    MagnetDrop {
        pos,
        item_id,
        count,
    }
}

#[test]
fn toggle_disables_and_reenables_pulling() {
    let loadout = loadout_with_magnet(1);
    let drops = [drop_at((1, 0, 0), "base:ore_iron", 4)];
    let bag = BagRoom::new(4);
    let mut policy = MagnetPolicy::new();

    assert_eq!(
        loadout
            .plan_magnet_pulls((0, 0, 0), &drops, &policy, &bag)
            .pulled,
        vec![0]
    );
    assert!(!policy.toggle());
    let off = loadout.plan_magnet_pulls((0, 0, 0), &drops, &policy, &bag);
    assert!(off.pulled.is_empty());
    assert_eq!(off.skipped, vec![(0, PullSkipReason::Disabled)]);

    policy.set_enabled(true);
    assert_eq!(
        loadout
            .plan_magnet_pulls((0, 0, 0), &drops, &policy, &bag)
            .pulled,
        vec![0]
    );
}

#[test]
fn missing_pull_accessory_skips_all_drops() {
    let loadout = Loadout::default();
    let drops = [drop_at((0, 0, 0), "base:ore_iron", 1)];
    let decision =
        loadout.plan_magnet_pulls((0, 0, 0), &drops, &MagnetPolicy::new(), &BagRoom::new(2));
    assert!(decision.pulled.is_empty());
    assert_eq!(decision.skipped, vec![(0, PullSkipReason::NoPullAccessory)]);
}

#[test]
fn range_check_supports_large_64bit_coordinates() {
    let origin: Coord = 10_000_000_000;
    let loadout = loadout_with_magnet(1);
    let drops = [
        drop_at((origin + 3, 0, origin + 4), "base:ore_copper", 2),
        drop_at((origin + 6, 0, origin), "base:ore_copper", 2),
        drop_at((origin, 0, origin), "base:ore_copper", 0),
    ];
    let decision = loadout.plan_magnet_pulls(
        (origin, 0, origin),
        &drops,
        &MagnetPolicy::new(),
        &BagRoom::new(4),
    );
    assert_eq!(decision.pulled, vec![0]);
    assert_eq!(
        decision.skipped,
        vec![
            (1, PullSkipReason::OutOfRange),
            (2, PullSkipReason::EmptyDrop),
        ]
    );
}

#[test]
fn blacklist_and_allowlist_filter_items() {
    let loadout = loadout_with_magnet(2);
    let drops = [
        drop_at((1, 0, 0), "base:cobble", 16),
        drop_at((2, 0, 0), "base:ore_iron", 3),
        drop_at((3, 0, 0), "base:dirt", 8),
    ];
    let bag = BagRoom::new(6);

    let mut blacklist = MagnetPolicy::new();
    assert!(blacklist.add_filter_item("base:cobble"));
    assert!(blacklist.add_filter_item("base:dirt"));
    let bl = loadout.plan_magnet_pulls((0, 0, 0), &drops, &blacklist, &bag);
    assert_eq!(bl.pulled, vec![1]);
    assert_eq!(
        bl.skipped,
        vec![(0, PullSkipReason::Filtered), (2, PullSkipReason::Filtered),]
    );

    let mut allowlist = MagnetPolicy::new();
    allowlist.filter_mode = MagnetFilterMode::Allowlist;
    allowlist.add_filter_item("base:ore_iron");
    let al = loadout.plan_magnet_pulls((0, 0, 0), &drops, &allowlist, &bag);
    assert_eq!(al.pulled, vec![1]);
    assert_eq!(
        al.skipped,
        vec![(0, PullSkipReason::Filtered), (2, PullSkipReason::Filtered),]
    );

    assert!(allowlist.remove_filter_item("base:ore_iron"));
    allowlist.clear_filter();
    assert!(!allowlist.allows_item("base:ore_iron"));
}

#[test]
fn full_bag_pauses_but_partial_stack_still_fits() {
    let loadout = loadout_with_magnet(1);
    let drops = [
        drop_at((1, 0, 0), "base:stone", 1),
        drop_at((1, 0, 1), "base:ore_iron", 4),
        drop_at((1, 0, 2), "base:ore_iron", 6),
        drop_at((1, 0, 3), "base:ore_iron", 1),
    ];
    let bag = BagRoom::new(0).with_partial("base:ore_iron", 10);
    let decision = loadout.plan_magnet_pulls((0, 0, 0), &drops, &MagnetPolicy::new(), &bag);
    assert_eq!(decision.pulled, vec![1, 2]);
    assert!(decision.paused_full);
    assert_eq!(
        decision.skipped,
        vec![(0, PullSkipReason::BagFull), (3, PullSkipReason::BagFull),]
    );
}

#[test]
fn disabling_pause_when_full_allows_pull_with_empty_bag_snapshot() {
    let loadout = loadout_with_magnet(1);
    let drops = [drop_at((1, 0, 0), "base:ore_iron", 2)];
    let mut policy = MagnetPolicy::new();
    policy.pause_when_full = false;
    let decision = loadout.plan_magnet_pulls((0, 0, 0), &drops, &policy, &BagRoom::new(0));
    assert_eq!(decision.pulled, vec![0]);
    assert!(!decision.paused_full);
    assert!(decision.skipped.is_empty());
}

#[test]
fn tick_limit_caps_pulled_count_per_tick() {
    let loadout = loadout_with_magnet(2);
    let drops = [
        drop_at((1, 0, 0), "base:ore_iron", 1),
        drop_at((2, 0, 0), "base:ore_copper", 1),
        drop_at((3, 0, 0), "base:ore_tin", 1),
    ];
    let mut policy = MagnetPolicy::new();
    policy.max_pulls_per_tick = Some(2);
    let decision = loadout.plan_magnet_pulls((0, 0, 0), &drops, &policy, &BagRoom::new(8));
    assert_eq!(decision.pulled, vec![0, 1]);
    assert_eq!(decision.skipped, vec![(2, PullSkipReason::TickLimit)]);
}

#[test]
fn standalone_radius_helper_works_with_charm_radius_and_serde() {
    let mut policy = MagnetPolicy::disabled();
    policy.filter_mode = MagnetFilterMode::Allowlist;
    policy.add_filter_item("base:ore_iron");
    let json = serde_json::to_string(&policy).unwrap();
    let mut restored: MagnetPolicy = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, policy);

    restored.set_enabled(true);
    let drops = [
        drop_at((MAGNET_RADIUS as Coord, 0, 0), "base:ore_iron", 1),
        drop_at((MAGNET_RADIUS as Coord + 1, 0, 0), "base:ore_iron", 1),
    ];
    let decision = plan_magnet_pulls_with_radius(
        MAGNET_RADIUS as u32,
        (0, 0, 0),
        &drops,
        &restored,
        &BagRoom::new(1),
    );
    assert_eq!(decision.pulled, vec![0]);
    assert_eq!(decision.skipped, vec![(1, PullSkipReason::OutOfRange)]);
}
