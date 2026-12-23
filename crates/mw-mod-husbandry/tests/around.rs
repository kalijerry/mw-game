//! 蜂箱看周围世界：宿主认得的方块表盖住全部突变条件；气候、近旁方块与乙醇经站点命令进场地。
use mw_mod_husbandry::{ApiarySite, NEAR_BLOCKS};
use mw_runtime::sites::supply_link::Piped;
use mw_runtime::sites::world_link::WorldRequest;
use mw_runtime::sites::Site;
use std::collections::BTreeSet;

#[test]
fn probe_list_matches_mutation_conditions() {
    let data = include_str!("../../mw-husbandry/data/bees.json");
    let wanted: BTreeSet<&str> = data
        .split("\"near_block\"")
        .skip(1)
        .filter_map(|rest| rest.split("\"block\"").nth(1)?.split('"').nth(1))
        .collect();
    assert_eq!(wanted, NEAR_BLOCKS.into_iter().collect());
}

#[test]
fn world_reads_fill_the_site_once_a_round_completes() {
    let mut hive = ApiarySite::place(&["wood"]).unwrap();
    hive.edit("climate", &["0", "2"]).unwrap();
    assert_eq!(hive.view().climate, (0, 2));
    hive.advance(0, 1_000, 7);
    let mut requests = hive.view().requests;
    // 半径四的立方体共 729 格，每条请求最多 64 格。
    assert_eq!(requests.len(), 12);
    let last = requests.pop().unwrap();
    for request in requests {
        answer(&mut hive, request, "other");
    }
    assert!(hive.view().near.is_empty(), "整轮答完才换记录");
    answer(&mut hive, last, "base:composter");
    assert_eq!(hive.view().near, ["base:composter".to_owned()]);
    // 存档读回不丢读数。
    let back = ApiarySite::decode(&hive.encode()).unwrap();
    assert_eq!(back.view(), hive.view());
}

#[test]
fn ethanol_from_pipes_is_only_taken_while_a_queen_works() {
    let mut hive = ApiarySite::place(&["wood"]).unwrap();
    assert_eq!(hive.view().thirst(), None);
    hive.edit("queen", &["field", "nectar"]).unwrap();
    assert_eq!(hive.view().thirst(), Some(("ethanol", 3000)));
    hive.edit("pour", &["ethanol", "2500"]).unwrap();
    assert_eq!(hive.view().tank_ethanol_micro, 2_500_000);
    assert_eq!(hive.view().thirst(), None, "不足一次突变的空位不补");
}

fn answer(hive: &mut ApiarySite, request: WorldRequest, block: &str) {
    let WorldRequest::Read { id, offsets } = request else {
        panic!("蜂箱只读世界");
    };
    let mut args = vec![id.to_string()];
    args.extend(offsets.iter().map(|_| block.to_owned()));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    hive.edit("world", &args).unwrap();
}
