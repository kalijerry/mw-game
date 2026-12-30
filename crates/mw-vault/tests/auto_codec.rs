//! 库网高级自动化配置编解码测试：阻塞策略与库存水位维持器的往返一致性与异常校验。

use mw_vault::auto_codec::{
    decode_blocking_policy, decode_level_keeper, decode_level_rule, encode_blocking_policy,
    encode_level_keeper, encode_level_rule, validate_level_rule,
};
use mw_vault::blocking::BlockingPolicy;
use mw_vault::codec::Names;
use mw_vault::level_keeper::{LevelKeeper, LevelRule, LevelState};
use mw_vault::media::Medium;
use mw_vault::Key;

struct TableNames;

impl Names for TableNames {
    fn name(&self, medium: Medium, key: Key) -> Option<String> {
        match (medium, key) {
            (Medium::Item, 7) => Some("iron_plate".into()),
            (Medium::Item, 12) => Some("gear_wheel".into()),
            (Medium::Fluid, 3) => Some("coolant".into()),
            _ => None,
        }
    }

    fn key(&self, medium: Medium, name: &str) -> Option<Key> {
        match (medium, name) {
            (Medium::Item, "iron_plate") => Some(7),
            (Medium::Item, "gear_wheel") => Some(12),
            (Medium::Fluid, "coolant") => Some(3),
            _ => None,
        }
    }
}

#[test]
fn blocking_policy_roundtrip_and_rejects_bad_bytes() {
    let custom = BlockingPolicy {
        blocking: false,
        isolate_by_recipe: true,
        max_in_flight: 3,
    };
    for policy in [BlockingPolicy::strict(), BlockingPolicy::relaxed(), custom] {
        let bytes = encode_blocking_policy(&policy);
        let decoded = decode_blocking_policy(&bytes).expect("decode valid blocking policy");
        assert_eq!(decoded, policy);
    }

    let mut bad_ver = encode_blocking_policy(&BlockingPolicy::strict());
    bad_ver[0] = 99;
    assert!(decode_blocking_policy(&bad_ver).is_err());

    let mut bad_flags = encode_blocking_policy(&BlockingPolicy::strict());
    bad_flags[1] |= 0x80;
    assert!(decode_blocking_policy(&bad_flags).is_err());

    let mut trailing = encode_blocking_policy(&BlockingPolicy::strict());
    trailing.push(0);
    assert!(decode_blocking_policy(&trailing).is_err());

    let short = &trailing[..trailing.len() - 2];
    assert!(decode_blocking_policy(short).is_err());
}

#[test]
fn level_rule_roundtrip_and_validation() {
    let names = TableNames;
    let item_rule = LevelRule {
        medium: Medium::Item,
        key: 7,
        low: 20,
        high: 100,
        max_batch: 30,
    };
    let fluid_rule = LevelRule {
        medium: Medium::Fluid,
        key: 3,
        low: 1_000,
        high: 4_000,
        max_batch: 0,
    };
    for rule in [item_rule, fluid_rule] {
        let bytes = encode_level_rule(&rule, &names).expect("encode valid rule");
        let decoded = decode_level_rule(&bytes, &names).expect("decode valid rule");
        assert_eq!(decoded, rule);
    }

    let zero_high = LevelRule {
        high: 0,
        low: 0,
        ..item_rule
    };
    assert!(validate_level_rule(&zero_high).is_err());
    assert!(encode_level_rule(&zero_high, &names).is_err());

    let inverted = LevelRule {
        low: 120,
        high: 100,
        ..item_rule
    };
    assert!(validate_level_rule(&inverted).is_err());
    assert!(encode_level_rule(&inverted, &names).is_err());

    let unknown = LevelRule {
        key: 999,
        ..item_rule
    };
    assert!(encode_level_rule(&unknown, &names).is_err());

    let mut trailing = encode_level_rule(&item_rule, &names).unwrap();
    trailing.push(1);
    assert!(decode_level_rule(&trailing, &names).is_err());
}

#[test]
fn level_keeper_roundtrip_preserves_state_and_order() {
    let names = TableNames;
    let r_item_a = LevelRule {
        medium: Medium::Item,
        key: 7,
        low: 10,
        high: 64,
        max_batch: 16,
    };
    let r_item_b = LevelRule {
        medium: Medium::Item,
        key: 12,
        low: 5,
        high: 20,
        max_batch: 0,
    };
    let r_fluid = LevelRule {
        medium: Medium::Fluid,
        key: 3,
        low: 500,
        high: 2_000,
        max_batch: 500,
    };

    let mut k1 = LevelKeeper::new();
    assert!(k1.restore(r_fluid, LevelState::Restocking));
    assert!(k1.restore(r_item_b, LevelState::Idle));
    assert!(k1.restore(r_item_a, LevelState::Restocking));

    let mut k2 = LevelKeeper::new();
    assert!(k2.restore(r_item_a, LevelState::Restocking));
    assert!(k2.restore(r_item_b, LevelState::Idle));
    assert!(k2.restore(r_fluid, LevelState::Restocking));

    let b1 = encode_level_keeper(&k1, &names).expect("encode k1");
    let b2 = encode_level_keeper(&k2, &names).expect("encode k2");
    assert_eq!(b1, b2, "编码结果应与插入顺序无关");

    let decoded = decode_level_keeper(&b1, &names).expect("decode keeper");
    assert_eq!(decoded, k1);
    assert_eq!(decoded.state(Medium::Item, 7), Some(LevelState::Restocking));
    assert_eq!(decoded.state(Medium::Item, 12), Some(LevelState::Idle));
    assert_eq!(
        decoded.state(Medium::Fluid, 3),
        Some(LevelState::Restocking)
    );

    // 非法迟滞状态字节应被拒绝
    let mut bad_state = b1.clone();
    let last = bad_state.len() - 1;
    bad_state[last] = 2;
    assert!(decode_level_keeper(&bad_state, &names).is_err());

    // 重复资源条目应被拒绝
    let mut single = LevelKeeper::new();
    assert!(single.restore(r_item_a, LevelState::Idle));
    let one_bytes = encode_level_keeper(&single, &names).unwrap();
    let entry = &one_bytes[5..];
    let mut dup = Vec::new();
    dup.push(1u8);
    dup.extend_from_slice(&2u32.to_le_bytes());
    dup.extend_from_slice(entry);
    dup.extend_from_slice(entry);
    assert!(decode_level_keeper(&dup, &names).is_err());
}
