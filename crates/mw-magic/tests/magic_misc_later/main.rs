//! 零散条目（后续批）玩法验收：读分片，驱动公开接口。期望值由登记册说明列手工推导。

use mw_content::{coverage, load_shard, shard_plan, Shard, ShardEntry};
use mw_magic::magic_essence_network_storage::Kind;
use mw_magic::magic_essence_research_2::Unlocks;
use mw_magic::magic_misc_later::*;
use mw_magic::{Essence, Spectrum};
use std::collections::BTreeMap;
mod generator_two_burns_six_heat_a_second_at_four_energy_each_ops;

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/magic-misc-later/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry(id: &str) -> ShardEntry {
    shard().entries.into_iter().find(|e| e.id == id).unwrap()
}

fn num(id: &str, key: &str) -> i64 {
    entry(id).fields[key].as_i64().unwrap()
}

const RIGID: Kind = Kind::Ess(Essence::Rigid);
const FLOW: Kind = Kind::Ess(Essence::Flow);

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan("magic-misc-later").unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 29);
}

#[test]
fn parcel_holds_eight_kinds_of_up_to_64_and_never_nests() {
    assert_eq!(num("base:parcel_packer", "max_kinds"), 8);
    assert_eq!(num("base:parcel_packer", "max_per_kind"), 64);
    let ok: Vec<(&str, u32)> = vec![
        ("a", 64),
        ("b", 1),
        ("c", 1),
        ("d", 1),
        ("e", 1),
        ("f", 1),
        ("g", 1),
        ("h", 1),
    ];
    let p = Parcel::pack(&ok).unwrap();
    assert_eq!(p.items().len(), 8);
    let mut nine = ok.clone();
    nine.push(("i", 1));
    assert_eq!(Parcel::pack(&nine), Err(PackError::TooManyKinds));
    assert_eq!(
        Parcel::pack(&[("a", 65)]),
        Err(PackError::TooMany("a".into()))
    );
    assert_eq!(
        Parcel::pack(&[("a", 40), ("a", 25)]),
        Err(PackError::TooMany("a".into())),
        "同种合并后再核对"
    );
    assert_eq!(Parcel::pack(&[(PARCEL_ID, 1)]), Err(PackError::Nested));
    assert_eq!(Parcel::pack(&[("a", 0)]), Err(PackError::Empty));
    assert_eq!(entry("base:parcel").fields["nestable"], false);
}

#[test]
fn unpacker_restores_list_or_pauses_keeping_the_parcel() {
    let p = Parcel::pack(&[("iron", 10), ("coal", 5)]).unwrap();
    let room = BTreeMap::from([("iron".to_string(), 10), ("coal".to_string(), 4)]);
    assert_eq!(p.unpack(&room), None, "煤放不下：整包暂停");
    let room = BTreeMap::from([("iron".to_string(), 64), ("coal".to_string(), 5)]);
    assert_eq!(
        p.unpack(&room),
        Some(vec![("coal".to_string(), 5), ("iron".to_string(), 10)])
    );
    assert_eq!(
        p.items().len(),
        2,
        "包裹本身不被消耗，由调用方在放得下时移除"
    );
}

#[test]
fn crafting_crate_matches_unlocked_non_essence_shaped_recipes() {
    let mut grid = std::array::from_fn(|_| None);
    grid[0] = Some("plank".to_string());
    grid[3] = Some("plank".to_string());
    let stick = Shaped {
        output: "stick".into(),
        grid: grid.clone(),
        research: None,
        essence: false,
    };
    let locked = Shaped {
        output: "gear".into(),
        grid: grid.clone(),
        research: Some("base:research_craft_auto".into()),
        essence: false,
    };
    let essence = Shaped {
        output: "dust".into(),
        grid: grid.clone(),
        research: None,
        essence: true,
    };
    let mut input: [Option<&str>; 9] = [None; 9];
    input[0] = Some("plank");
    input[3] = Some("plank");
    let mut u = Unlocks::default();
    assert_eq!(
        auto_craft(&input, std::slice::from_ref(&essence), &u),
        None,
        "不做谐质配方"
    );
    assert_eq!(
        auto_craft(&input, std::slice::from_ref(&locked), &u),
        None,
        "未解锁"
    );
    u.grant("base:research_craft_auto");
    assert_eq!(auto_craft(&input, &[locked], &u), Some("gear"));
    assert_eq!(auto_craft(&input, &[stick], &u), Some("stick"));
}

#[test]
fn shield_absorbs_twenty_and_recovers_after_thirty_quiet_seconds() {
    assert_eq!(num("base:charm_shield", "absorb"), 20);
    let mut s = Shield::new();
    assert_eq!(s.hit(15), 0);
    assert_eq!(s.hit(10), 5, "余 5 点吸收完，穿过 5");
    assert_eq!(s.left(), 0);
    s.step(29_999, false);
    assert_eq!(s.left(), 0);
    s.step(1, false);
    assert_eq!(s.left(), 20);
    // 脱战时间被受击打断。
    s.hit(1);
    s.step(20_000, false);
    s.hit(1);
    s.step(29_999, false);
    assert_eq!(s.left(), 18);
    s.step(1, false);
    assert_eq!(s.left(), 20);
}

#[test]
fn nourish_eats_below_half_once_per_ten_seconds() {
    let mut n = Nourish::default();
    assert!(!n.step(0, 10, 20, true), "正好一半不吃");
    assert!(n.step(0, 9, 20, true));
    assert!(!n.step(9_999, 0, 20, true));
    assert!(n.step(1, 0, 20, true));
    assert!(!n.step(10_000, 0, 20, false), "没有食物");
}

#[test]
fn reach_and_bags() {
    assert_eq!(reach(4, true), 6);
    let mut p = Pouch::default();
    assert_eq!(num("base:bag_pouch", "slots"), 27);
    // 27 格各 64：1,728 件刚好放满，再放 1 件放不下。
    assert_eq!(p.insert("stone", 27 * 64, 64), 0);
    assert_eq!(p.used(), 27);
    assert_eq!(p.insert("dirt", 1, 64), 1);
    assert_eq!(p.count("stone"), 1_728);
    let mut b = SingleBag::default();
    assert_eq!(b.put("stone", 5_000), 904);
    assert_eq!(b.count(), 4_096);
    assert_eq!(b.put("dirt", 1), 1, "只存一种");
    assert_eq!(b.place_one(), Some("stone".to_string()));
    assert_eq!(b.count(), 4_095);
}

#[test]
fn alloy_chain_numbers() {
    assert_eq!(
        alloy_need(),
        Spectrum::new(&[(Essence::Tough, 12), (Essence::Cast, 12)])
    );
    // 稳定度 60：基准 40 加 2 对对称副底座各 +10。
    let two_pairs = [
        Some("a"),
        Some("b"),
        None,
        None,
        Some("a"),
        Some("b"),
        None,
        None,
    ];
    assert!(start_alloy(&two_pairs).is_ok());
    let one_pair = [Some("a"), None, None, None, Some("a"), None, None, None];
    assert_eq!(start_alloy(&one_pair).unwrap_err().deficit(), 10);
    assert_eq!(compress_alloy(20), (2, 2));
    assert_eq!(uncompress_alloy(3), 27);
    assert_eq!(weave_cloth(13), (2, 1));
    assert_eq!(num("base:harmony_alloy_ingot", "stability"), 60);
}
