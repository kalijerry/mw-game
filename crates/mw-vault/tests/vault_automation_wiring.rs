//! 库网高级自动化跨模块集成测试：阻塞隔离、水位维持、子网透传与编解码。

use mw_vault::auto_codec::{
    decode_blocking_policy, decode_level_keeper, decode_level_rule, encode_blocking_policy,
    encode_level_keeper, encode_level_rule, validate_level_rule,
};
use mw_vault::blocking::{
    check_blocking, select_next_order, BlockingDecision, BlockingPolicy, BlockingTarget,
};
use mw_vault::codec::Names;
use mw_vault::federation::NetId;
use mw_vault::level_keeper::{LevelAction, LevelKeeper, LevelRule, LevelState};
use mw_vault::media::Medium;
use mw_vault::restock::Commitments;
use mw_vault::subnet::{ResourceFilter, Subnet, SubnetError, SubnetRouter, TunnelPolicy};
use mw_vault::Key;

const ORE: Key = 10;
const PLATE: Key = 20;
const SCRAP: Key = 30;
const COOLANT: Key = 5;
const CARD_A: u32 = 101;
const CARD_B: u32 = 102;
const CARD_C: u32 = 103;
const ROOT: NetId = 0;
const HUB: NetId = 1;
const LEAF: NetId = 2;
const SIB: NetId = 3;

struct CatalogNames;
impl Names for CatalogNames {
    fn name(&self, m: Medium, k: Key) -> Option<String> {
        let s = match (m, k) {
            (Medium::Item, ORE) => "raw_ore",
            (Medium::Item, PLATE) => "alloy_plate",
            (Medium::Item, SCRAP) => "metal_scrap",
            (Medium::Fluid, COOLANT) => "coolant_fluid",
            _ => return None,
        };
        Some(s.into())
    }
    fn key(&self, m: Medium, n: &str) -> Option<Key> {
        match (m, n) {
            (Medium::Item, "raw_ore") => Some(ORE),
            (Medium::Item, "alloy_plate") => Some(PLATE),
            (Medium::Item, "metal_scrap") => Some(SCRAP),
            (Medium::Fluid, "coolant_fluid") => Some(COOLANT),
            _ => None,
        }
    }
}

fn net(id: NetId, parent: Option<NetId>, i: ResourceFilter, o: ResourceFilter, p: bool) -> Subnet {
    let policy = TunnelPolicy {
        inbound: i,
        outbound: o,
        passthrough: p,
    };
    Subnet { id, parent, policy }
}

fn build_router(hub_pass: bool) -> SubnetRouter {
    let mut r = SubnetRouter::new();
    let allow_in = || ResourceFilter::allow_only([(Medium::Item, ORE), (Medium::Fluid, COOLANT)]);
    let allow_out = || ResourceFilter::allow_only([(Medium::Item, PLATE)]);
    r.register(net(HUB, Some(ROOT), allow_in(), allow_out(), hub_pass))
        .unwrap();
    r.register(net(LEAF, Some(HUB), allow_in(), allow_out(), false))
        .unwrap();
    let deny = ResourceFilter::deny([(Medium::Item, SCRAP)]);
    r.register(net(
        SIB,
        Some(ROOT),
        deny,
        ResourceFilter::allow_all(),
        false,
    ))
    .unwrap();
    r
}

fn rule(medium: Medium, key: Key, low: u64, high: u64, max_batch: u64) -> LevelRule {
    LevelRule {
        medium,
        key,
        low,
        high,
        max_batch,
    }
}

#[test]
fn blocking_modes_and_isolation_roundtrip_via_auto_codec() {
    let strict = BlockingPolicy::strict();
    let iso = BlockingPolicy {
        blocking: false,
        isolate_by_recipe: true,
        max_in_flight: 0,
    };
    let cap = BlockingPolicy {
        blocking: false,
        isolate_by_recipe: false,
        max_in_flight: 1,
    };
    let relaxed = BlockingPolicy::relaxed();
    assert!(!strict.mix_risk() && relaxed.mix_risk());

    let t = BlockingTarget {
        occupied_items: 2,
        occupied_fluid_ml: 100,
        active_card: Some(CARD_A),
        in_flight_batches: 1,
    };
    let q = [CARD_B, CARD_A, CARD_C];
    assert_eq!(select_next_order(&strict, &t, &q), None);
    let not_empty = BlockingDecision::TargetNotEmpty {
        items: 2,
        fluid_ml: 100,
    };
    assert_eq!(check_blocking(&strict, &t, CARD_A), not_empty);
    assert_eq!(select_next_order(&iso, &t, &q), Some(1));
    let mismatch = BlockingDecision::RecipeMismatch {
        active: CARD_A,
        incoming: CARD_B,
    };
    assert_eq!(check_blocking(&iso, &t, CARD_B), mismatch);
    let limit = BlockingDecision::BatchLimitReached {
        in_flight: 1,
        limit: 1,
    };
    assert_eq!(check_blocking(&cap, &t, CARD_A), limit);

    for p in [strict, iso, cap, relaxed] {
        let dec = decode_blocking_policy(&encode_blocking_policy(&p)).unwrap();
        assert_eq!(dec, p);
        for &c in &q {
            assert_eq!(check_blocking(&dec, &t, c), check_blocking(&p, &t, c));
        }
    }
}

#[test]
fn level_keeper_commitments_persist_mid_restock() {
    let names = CatalogNames;
    let mut keeper = LevelKeeper::new();
    assert!(keeper.set(rule(Medium::Item, PLATE, 20, 100, 30)));
    assert!(keeper.set(rule(Medium::Fluid, COOLANT, 500, 2_000, 0)));

    let (mut stock, mut c) = (10u64, Commitments::default());
    let acts = keeper.tick_all(|m, k| match (m, k) {
        (Medium::Item, PLATE) => (stock, c),
        (Medium::Fluid, COOLANT) => (1_000, Commitments::default()),
        _ => (0, Commitments::default()),
    });
    assert_eq!(acts, vec![(Medium::Item, PLATE, LevelAction::Request(30))]);
    c.requested += 30;
    assert_eq!(
        keeper.state(Medium::Item, PLATE),
        Some(LevelState::Restocking)
    );

    // 读档恢复保留在制/在途承诺与 Restocking 状态。
    c.start(20);
    c.ship(10);
    let saved = encode_level_keeper(&keeper, &names).unwrap();
    let mut r = decode_level_keeper(&saved, &names).unwrap();
    assert_eq!(r, keeper);

    assert_eq!(
        r.tick_one(Medium::Item, PLATE, stock, &c),
        Some(LevelAction::Request(30))
    );
    c.requested += 30;
    c.start(40);
    c.ship(50);
    c.land(60);
    stock += 60;
    assert_eq!(c.total(), 0);
    assert_eq!(
        r.tick_one(Medium::Item, PLATE, stock, &c),
        Some(LevelAction::Request(30))
    );
    c.requested += 30;
    c.start(30);
    c.ship(30);
    c.land(30);
    stock += 30;
    assert_eq!(
        r.tick_one(Medium::Item, PLATE, stock, &c),
        Some(LevelAction::Stop)
    );
    assert_eq!(r.state(Medium::Item, PLATE), Some(LevelState::Idle));
    assert_eq!(
        r.tick_one(Medium::Item, PLATE, 50, &Commitments::default()),
        Some(LevelAction::Hold)
    );
}

#[test]
fn subnet_passthrough_and_filters_isolate_traffic() {
    let mut closed = build_router(false);
    let cyc_self = Subnet {
        id: LEAF,
        parent: Some(LEAF),
        policy: TunnelPolicy::default(),
    };
    let cyc_anc = Subnet {
        id: HUB,
        parent: Some(LEAF),
        policy: TunnelPolicy::default(),
    };
    assert_eq!(closed.register(cyc_self), Err(SubnetError::Cycle));
    assert_eq!(closed.register(cyc_anc), Err(SubnetError::Cycle));

    assert!(!closed.route_allowed(ROOT, LEAF, Medium::Item, ORE));
    assert!(!closed.route_allowed(LEAF, ROOT, Medium::Item, PLATE));
    assert!(closed.route_allowed(ROOT, SIB, Medium::Item, ORE));
    assert!(!closed.route_allowed(ROOT, SIB, Medium::Item, SCRAP));

    let open = build_router(true);
    assert!(open.route_allowed(ROOT, LEAF, Medium::Item, ORE));
    assert!(open.route_allowed(ROOT, LEAF, Medium::Fluid, COOLANT));
    assert!(!open.route_allowed(ROOT, LEAF, Medium::Item, SCRAP));
    assert!(open.route_allowed(LEAF, ROOT, Medium::Item, PLATE));
    assert!(!open.route_allowed(LEAF, ROOT, Medium::Item, ORE));
    assert_eq!(
        open.reachable_for(ROOT, Medium::Item, ORE),
        vec![ROOT, HUB, LEAF, SIB]
    );
    assert_eq!(open.reachable_for(ROOT, Medium::Item, SCRAP), vec![ROOT]);
}

#[test]
fn auto_codec_rejects_corrupted_and_invalid_payloads() {
    let names = CatalogNames;
    let base = rule(Medium::Item, ORE, 10, 50, 20);
    let rb = encode_level_rule(&base, &names).unwrap();
    assert_eq!(decode_level_rule(&rb, &names).unwrap(), base);
    assert!(validate_level_rule(&rule(Medium::Item, ORE, 0, 0, 0)).is_err());
    assert!(validate_level_rule(&rule(Medium::Item, ORE, 60, 50, 0)).is_err());
    assert!(encode_level_rule(&rule(Medium::Item, 999, 10, 50, 0), &names).is_err());

    let pol = encode_blocking_policy(&BlockingPolicy::strict());
    assert!(decode_blocking_policy(&[]).is_err());
    assert!(decode_blocking_policy(&[99, 0, 0, 0, 0, 0]).is_err());
    let mut bad_flag = pol.clone();
    bad_flag[1] |= 0x40;
    assert!(decode_blocking_policy(&bad_flag).is_err());
    assert!(decode_blocking_policy(&pol[..pol.len() - 1]).is_err());
    let mut extra = pol;
    extra.push(0);
    assert!(decode_blocking_policy(&extra).is_err());

    let mut keeper = LevelKeeper::new();
    keeper.set(base);
    let kb = encode_level_keeper(&keeper, &names).unwrap();
    let mut bad_state = kb.clone();
    *bad_state.last_mut().unwrap() = 2;
    assert!(decode_level_keeper(&bad_state, &names).is_err());
    let mut k_extra = kb.clone();
    k_extra.push(0);
    assert!(decode_level_keeper(&k_extra, &names).is_err());

    let entry = &kb[5..];
    let mut dup = vec![1u8];
    dup.extend_from_slice(&2u32.to_le_bytes());
    dup.extend_from_slice(entry);
    dup.extend_from_slice(entry);
    assert!(decode_level_keeper(&dup, &names).is_err());
}
