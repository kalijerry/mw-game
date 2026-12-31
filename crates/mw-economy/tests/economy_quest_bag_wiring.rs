//! 经济账本跨模块接线测试：任务、工分兑换、奖励袋、奖杯通知、指南导航与规范存档。
use mw_economy::*;
use std::collections::{BTreeMap, BTreeSet};

fn make_issuer(seed: u64) -> Issuer {
    let known = |k: &str| {
        matches!(
            k,
            "torch" | "coal" | "pouch" | "charcoal" | "strap" | "leather_pack"
        )
    };
    Issuer::from_json(seed, BAGS_JSON, &known, &|_| false).unwrap()
}

fn quest(id: &str, goal: Goal, star: bool, reward: Reward) -> Quest {
    Quest {
        id: id.into(),
        chapter: "c1".into(),
        goal,
        star,
        reward,
        optional: false,
    }
}

fn sample_quests() -> Vec<Quest> {
    let g_del = Goal::Deliver {
        item: "crate".into(),
        qty: 10,
    };
    let r_item = Reward::Items(vec![("torch".into(), 3)]);
    vec![
        quest(
            "q_wire",
            Goal::Obtain("ore".into()),
            false,
            Reward::Coins(1),
        ),
        quest("q_mill", Goal::Place("mill".into()), true, Reward::Coins(5)),
        quest("q_bag", Goal::Form("pack".into()), false, Reward::Bag(2)),
        quest("q_items", g_del, false, r_item),
    ]
}

fn add_item(inv: &mut BTreeMap<String, u32>, key: &str, count: u32) {
    *inv.entry(key.to_owned()).or_default() += count;
}

#[test]
fn quest_reward_coin_and_bag_conservation_wiring() {
    let qs = sample_quests();
    let market = Exchange::from_json(EXCHANGE_JSON).unwrap();
    let (mut book, mut acc, mut issuer) = (Book::default(), Account::new(0), make_issuer(77));
    let (mut inv, mut notices) = (BTreeMap::<String, u32>::new(), NoticeQueue::default());
    let del = Event::Delivered {
        item: "crate".into(),
        qty: 10,
    };
    let events = [
        (10, 100, Event::Obtained("ore".into())),
        (11, 100, Event::Placed("mill".into())),
        (12, 100, Event::Formed("pack".into())),
        (13, 101, del),
    ];
    let done = book.apply_all(&qs, &events);
    assert_eq!(done, ["q_wire", "q_mill", "q_bag", "q_items"]);

    let mut earned = 0u64;
    for (idx, qid) in done.iter().enumerate() {
        let reward = book.claim(&qs, qid).unwrap();
        assert_eq!(book.claim(&qs, qid), Err(ClaimError::AlreadyClaimed));
        match reward {
            Reward::Coins(n) => {
                acc.coins += u64::from(n);
                earned += u64::from(n);
                assert!(notices.push(100 + idx as u64, qid));
            }
            Reward::Bag(tier) => {
                let bag = issuer.issue(1000 + idx as u64, 100, tier).unwrap();
                assert_eq!(issuer.open(bag.id, false), Err(OpenError::NoSpace));
                let (rc, fresh) = issuer.open_once(bag.id, true).unwrap();
                assert!(fresh);
                rc.items.iter().for_each(|(k, c)| add_item(&mut inv, k, *c));
                assert_eq!(issuer.open_once(bag.id, true), Ok((rc, false)));
            }
            Reward::Items(its) => its.iter().for_each(|(k, c)| add_item(&mut inv, k, *c)),
        }
    }
    assert_eq!(
        (earned, acc.coins),
        (u64::from(REWARD_NORMAL + REWARD_STAR), 6)
    );

    let (k1, c1) = market.buy(&mut acc, "wire", 1, 2, 1).unwrap();
    let (k2, c2) = market.buy(&mut acc, "copper_ingot", 1, 2, 1).unwrap();
    add_item(&mut inv, &k1, c1);
    add_item(&mut inv, &k2, c2);
    assert_eq!(acc.coins, 1);
    assert_eq!(inv.get("wire"), Some(&32));
    assert_eq!(inv.get("copper_ingot"), Some(&16));
    assert_eq!(inv.get("torch"), Some(&3));
    let err = market.buy(&mut acc, "copper_ingot", 1, 2, 1);
    assert_eq!(err, Err(BuyError::NotEnough { need: 2, have: 1 }));
    assert_eq!(acc.bought("copper_ingot", 1), 1);

    let bad = vec![
        Quest {
            id: "b1".into(),
            reward: Reward::Coins(1),
            ..qs[1].clone()
        },
        Quest {
            id: "b2".into(),
            reward: Reward::Bag(0),
            ..qs[2].clone()
        },
        Quest {
            id: "b3".into(),
            reward: Reward::Bag(5),
            ..qs[2].clone()
        },
    ];
    assert_eq!(check_rewards(&bad, &BTreeSet::new()).len(), 3);
    assert_eq!(notices.pop(), Some((100, "q_wire".into())));
    assert_eq!(notices.pop(), Some((101, "q_mill".into())));
    assert_eq!(notices.pop(), None);
}

#[test]
fn exchange_zero_times_and_star_claim_override() {
    let market = Exchange::from_json(EXCHANGE_JSON).unwrap();
    let mut acc = Account::new(5);
    assert_eq!(
        market.buy(&mut acc, "wire", 0, 2, 9),
        Ok(("wire".into(), 0))
    );
    assert_eq!((acc.coins, acc.bought("wire", 9)), (5, 0));
    assert_eq!(
        market.buy(&mut acc, "torch", 0, 2, 9),
        Err(BuyError::NotUnlocked)
    );
    assert_eq!(
        market.buy(&mut acc, "ghost", 0, 2, 9),
        Err(BuyError::Unknown)
    );
    assert_eq!(
        market.buy(&mut acc, "wire", 1, 2, 3),
        Ok(("wire".into(), 32))
    );
    assert_eq!(
        market.buy(&mut acc, "wire", 0, 2, 2),
        Err(BuyError::NotUnlocked)
    );
    assert_eq!(acc.coins, 2);

    let tampered = [quest(
        "s",
        Goal::Reach("p".into()),
        true,
        Reward::Coins(999),
    )];
    let mut book = Book::default();
    assert_eq!(
        book.apply(&tampered, 1, 42, &Event::Reached("p".into())),
        ["s"]
    );
    assert_eq!(book.claim(&tampered, "s"), Ok(Reward::Coins(REWARD_STAR)));
}

#[test]
fn save_roundtrip_cross_tag_isolation_and_invariants() {
    let mut acc = Account::new(10);
    Exchange::from_json(EXCHANGE_JSON)
        .unwrap()
        .buy(&mut acc, "copper_ingot", 1, 2, 2)
        .unwrap();
    let qs = sample_quests();
    let mut book = Book::default();
    book.apply(&qs, 1, 7, &Event::Obtained("ore".into()));
    book.claim(&qs, "q_wire").unwrap();

    let mut tr = Trophies::new([
        ("low_e".into(), Challenge::LowEnergy { limit: 100 }),
        (
            "no_t".into(),
            Challenge::NoTool {
                tool: "drill".into(),
            },
        ),
    ]);
    tr.milestone("m1", 5, 1, 7).unwrap();
    assert!(tr.enroll("low_e", 1) && tr.on_energy(1, 100).is_empty());
    let awards = tr.finish_phase(1, 2, 7);
    assert_eq!(
        (awards.len(), awards[0].id.as_str(), awards[0].event_id),
        (1, "low_e", None)
    );

    let mut nq = NoticeQueue::default();
    assert!(nq.push(5, "m1"));
    let mut nav = Nav::default();
    for h in [
        Help::None,
        Help::Guide("intro".into()),
        Help::Recipe("wire".into()),
        Help::Quest("q".into()),
    ] {
        nav.open(h);
    }
    let mut issuer = make_issuer(99);
    issuer.issue(1, 7, 1).unwrap();

    let enc = [
        acc.encode(),
        book.encode(),
        tr.encode(),
        nq.encode(),
        nav.encode(),
        issuer.encode(),
    ];
    assert_eq!(Account::decode(&enc[0]).unwrap(), acc);
    assert_eq!(Book::decode(&enc[1]).unwrap(), book);
    assert_eq!(Trophies::decode(&enc[2]).unwrap(), tr);
    assert_eq!(NoticeQueue::decode(&enc[3]).unwrap(), nq);
    assert_eq!(Nav::decode(&enc[4]).unwrap(), nav);
    assert_eq!(Issuer::decode(&enc[5]).unwrap(), issuer);
    for (i, b) in enc.iter().enumerate() {
        assert_eq!(Account::decode(b).is_ok(), i == 0);
        assert_eq!(Book::decode(b).is_ok(), i == 1);
        assert_eq!(Trophies::decode(b).is_ok(), i == 2);
        assert_eq!(NoticeQueue::decode(b).is_ok(), i == 3);
        assert_eq!(Nav::decode(b).is_ok(), i == 4);
        assert_eq!(Issuer::decode(b).is_ok(), i == 5);
    }

    let (mut bad_ver, mut padded) = (enc[0].clone(), enc[0].clone());
    bad_ver[0] = 2;
    padded.push(b' ');
    assert!(Account::decode(&bad_ver).is_err() && Account::decode(&padded).is_err());
    let bad_book = [
        &[1, 2][..],
        br#"{"done":{},"progress":{},"claimed":["q_wire"],"seen_events":[1]}"#,
    ]
    .concat();
    let bad_tr = [&[1, 3][..], br#"{"challenges":{"e":{"LowEnergy":{"limit":10}}},"awarded":{},"enrolled":{"e":{"phase":1,"used":11}},"failed":{},"finished":null}"#].concat();
    assert!(Book::decode(&bad_book).is_err() && Trophies::decode(&bad_tr).is_err());

    let mut rnav = Nav::decode(&enc[4]).unwrap();
    assert_eq!(rnav.back(), Some(Help::Recipe("wire".into())));
    assert_eq!(rnav.back(), Some(Help::Guide("intro".into())));
    assert_eq!(rnav.back(), None);
}

#[test]
fn multi_player_ordering_determinism_and_table_bounds() {
    let qs = sample_quests();
    let (p_a, p_b) = (u64::MAX - 1, 1u64 << 40);
    let d = |qty| Event::Delivered {
        item: "crate".into(),
        qty,
    };
    let events = [
        (5, p_a, Event::OrderCancelled),
        (1, p_a, Event::Obtained("ore".into())),
        (1, p_b, Event::Obtained("ore".into())),
        (2, p_b, d(4)),
        (3, p_a, d(6)),
    ];
    let (mut bs, mut is) = (Book::default(), make_issuer(12345));
    for (eid, pid, ev) in &events {
        bs.apply(&qs, *eid, *pid, ev);
        is.issue(*eid, *pid, 1).unwrap();
        bs = Book::decode(&bs.encode()).unwrap();
        is = Issuer::decode(&is.encode()).unwrap();
    }
    let (mut bb, mut ib) = (Book::default(), make_issuer(12345));
    bb.apply_all(&qs, &events);
    for (eid, pid, _) in &events {
        ib.issue(*eid, *pid, 1).unwrap();
    }
    assert_eq!((bs.encode(), is.encode()), (bb.encode(), ib.encode()));
    assert_eq!(
        (bs.team_done("q_wire"), bs.team_done("q_items")),
        (Some(p_a), Some(p_a))
    );
    assert!(is.table(0).is_none() && is.table(5).is_none());
    assert!((1..=4).all(|tier| is.table(tier).is_some()));
    assert_eq!(is.issue(999, p_a, 9), Err(IssueError::UnknownTier));
}
