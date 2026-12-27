//! 从有机废料到灌注、区域作业，覆盖存档和竞争写入。
use mw_mod_magic::{LifeCore, LifeReactor};
use mw_runtime::sites::{
    world_link::{Stocked, WorldRequest, WorldRequests},
    Site,
};

fn answer(core: &mut LifeCore, names: &[&str]) {
    let (id, len) = core
        .view()
        .world_requests()
        .into_iter()
        .find_map(|r| match r {
            WorldRequest::Read { id, offsets } => Some((id.to_string(), offsets.len())),
            _ => None,
        })
        .unwrap();
    let mut args = vec![id.as_str()];
    args.extend_from_slice(names);
    args.resize(len + 1, "base:air");
    core.edit("world", &args).unwrap();
}

fn fueled() -> LifeCore {
    let mut reactor = LifeReactor::place(&[]).unwrap();
    reactor.edit("store", &["organic_waste", "25"]).unwrap();
    reactor.advance(0, 25000, 0);
    let amount = reactor.view().ml.to_string();
    reactor.edit("drain", &["life_essence", &amount]).unwrap();
    let mut core = LifeCore::place(&["3"]).unwrap();
    core.edit("fill", &["life_essence", &amount]).unwrap();
    core.advance(0, 1, 0);
    core
}

#[test]
fn infusion_locks_discount_and_returns_replaced_orbs() {
    let mut c = fueled();
    answer(
        &mut c,
        &[
            "base:life_altar_rune_efficiency",
            "base:life_altar_rune_flow",
        ],
    );
    for (orb, cap) in [
        ("life_orb_t1", 15000),
        ("life_orb_t2", 35000),
        ("life_orb_t3", 135000),
    ] {
        c.edit("store", &[orb, "1"]).unwrap();
        assert_eq!(c.view().cap_ml, cap);
        assert_eq!(c.view().accepts(orb), 0);
    }
    assert_eq!(c.view().speed, 25);
    c.edit("store", &["stone", "1"]).unwrap();
    c.edit("infuse", &["rune_blank"]).unwrap();
    c.advance(1, 3001, 0);
    answer(&mut c, &[]);
    let mut c = LifeCore::decode(&c.encode()).unwrap();
    assert_eq!(c.view().job, Some(("rune_blank", 75, 475)));
    c.advance(3001, 23001, 0);
    assert_eq!(c.view().ml, 25);
    assert_eq!(c.view().stock().len(), 3);
    let items = String::from_utf8(c.dismantle(None).unwrap()).unwrap();
    for item in ["life_orb_t1", "life_orb_t2", "life_orb_t3", "rune_blank"] {
        assert!(items.contains(&format!("{item}*1")));
    }
}

#[test]
fn base_stops_decay_of_reserve() {
    let mut c = fueled();
    c.edit("store", &["life_orb_t1", "1"]).unwrap();
    c.edit("fill", &["life_essence", "15000"]).unwrap();
    c.advance(1, 3001, 0);
    assert_eq!(c.view().ml, 14997);
    answer(&mut c, &["base:life_altar_base"]);
    c.advance(3001, 6001, 0);
    assert_eq!(c.view().ml, 14997);
}

#[test]
fn field_writes_commit_once() {
    let mut c = fueled();
    c.edit("store", &["torch", "1"]).unwrap();
    answer(
        &mut c,
        &[
            "base:area_harvester",
            "base:area_irrigator",
            "base:area_lighter",
            "base:area_collector",
            "base:chest",
        ],
    );
    answer(
        &mut c,
        &[
            "base:crop_wheat_s4",
            "base:water",
            "base:crop_wheat_s2",
            "base:grass_tuft",
            "base:grass_tuft",
        ],
    );
    assert_eq!(c.view().collector, Some([1, 0, 0]));
    c.edit("gather", &[]).unwrap();
    assert!(c.edit("gather", &[]).is_err());
    assert_eq!(c.view().ml, 420);
    let mut c = LifeCore::decode(&c.encode()).unwrap();
    assert!(c.view().irrigating);
    assert_eq!(c.view().world_requests().len(), 2);
    for r in c.view().world_requests() {
        let WorldRequest::Write {
            id,
            block,
            expect: Some(old),
            ..
        } = r
        else {
            panic!()
        };
        let ok = match old.as_str() {
            "base:air" => {
                assert_eq!(block, "base:torch_floor");
                "0"
            }
            "base:crop_wheat_s4" => {
                assert_eq!(block, "base:air");
                "1"
            }
            _ => panic!(),
        };
        let id = id.to_string();
        c.edit("done", &[&id, ok]).unwrap();
        assert!(c.edit("done", &[&id, ok]).is_err());
    }
    assert_eq!(c.view().stock(), vec![("produce_wheat".into(), 1)]);
    assert_eq!((c.view().torches, c.view().ml), (1, 440));
}

#[test]
fn irrigation_requires_water() {
    let mut c = fueled();
    answer(&mut c, &["base:area_irrigator"]);
    answer(&mut c, &["base:crop_wheat_s1"]);
    assert!(c.view().world_requests().is_empty());
    assert_eq!(c.view().ml, 500);
}

#[test]
fn substitute_essence_for_glass_or_bronze() {
    for (item, product, cost) in [
        ("cobble", "life_altar_base", 750),
        ("life_altar_rune_orb", "life_orb_t1", 1000),
    ] {
        let mut c = fueled();
        c.edit("store", &[item, "1"]).unwrap();
        c.edit("infuse", &[product]).unwrap();
        c.edit("fill", &["life_essence", &(cost - 500).to_string()])
            .unwrap();
        c.advance(1, 50001, 0);
        assert_eq!(c.view().ml, 0);
        assert_eq!(c.view().stock(), vec![(product.to_owned(), 1)]);
    }
}

#[test]
fn old_job_keeps_original_cost() {
    // 旧版一级核心，余液 200 毫升，空白符文已经灌入 300 毫升。
    let mut bytes = vec![1, 1, 0, 0];
    bytes.extend(200_000u64.to_le_bytes());
    bytes.extend(0u64.to_le_bytes());
    bytes.extend([1, 0]);
    bytes.extend(300_000u64.to_le_bytes());
    bytes.extend([0; 7]);
    let mut c = LifeCore::decode(&bytes).unwrap();
    assert_eq!(c.view().job, Some(("rune_blank", 300, 500)));
    c.advance(0, 10000, 0);
    assert_eq!(c.view().stock(), vec![("rune_blank".into(), 1)]);
}

#[test]
fn failed_harvest_is_refunded_and_does_not_create_food() {
    let mut c = fueled();
    answer(&mut c, &["base:area_harvester"]);
    answer(&mut c, &["base:crop_unknown_s4", "base:crop_berry_s4"]);
    let WorldRequest::Write { id, expect, .. } = c.view().world_requests().remove(0) else {
        panic!()
    };
    assert_eq!(expect.as_deref(), Some("base:crop_berry_s4"));
    c.edit("done", &[&id.to_string(), "0"]).unwrap();
    assert_eq!(c.view().ml, 500);
    assert!(c.view().stock().is_empty());
}
