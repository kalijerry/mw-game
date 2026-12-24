//! 铭刻台：候选由服务端的数值算出，铭刻在服务端结算（#3715）。
use crate::world;
use mw_net_glue::Stepper;
use mw_play::EnchantOp;
use mw_player::FrameInput;
use mw_world::AIR;

/// 要挖的那一格：脚边地面。
const AT: [i32; 3] = [1, -1, 0];
const TABLE: [i32; 3] = [2, 0, 0];

/// 挖天然矿石攒历练，直到至少 `want` 点。
pub(crate) fn earn(b: &mut Stepper, want: u64) {
    b.hold("iron_pick", 1).unwrap();
    for _ in 0..40 {
        if b.game.player_progress().xp >= want {
            return;
        }
        b.set(AT, "base:ore_iron").unwrap();
        for _ in 0..10 {
            b.frame(FrameInput::default());
        }
        b.aim([1.5, -0.02, 0.5]);
        let at = b.at(AT[0], AT[1], AT[2]);
        for _ in 0..2000 {
            if b.game.block(at) == Some(AIR) {
                break;
            }
            b.frame(FrameInput {
                attack_held: true,
                ..Default::default()
            });
        }
        b.settle().unwrap();
        b.beats(5).unwrap();
    }
    panic!("攒不到 {want} 点历练");
}

/// 摆好台子与材料，返回铁镐所在格。
fn prepare(b: &mut Stepper) -> usize {
    for catalyst in ["fiber", "quartz", "coal", "copper_ingot"] {
        b.hold(catalyst, 8).unwrap();
    }
    b.set(TABLE, "base:inscription_table").unwrap();
    b.beats(10).unwrap();
    let item = b.items.id("iron_pick").unwrap();
    (0..36)
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == item))
        .unwrap()
}

fn cell(b: &Stepper, rel: [i32; 3]) -> [mw_world::Coord; 3] {
    let at = b.at(rel[0], rel[1], rel[2]);
    [at.x, at.y, at.z]
}

fn offers(b: &mut Stepper, slot: usize) -> Vec<mw_play::RouteOffer> {
    let table = cell(b, TABLE);
    let (_, offers) = b
        .game
        .preview_enchant(table, slot as u16, &b.inv, b.mode)
        .expect("应有候选");
    offers
}

/// 发给服务端并等背包回来。
fn send(b: &mut Stepper, op: EnchantOp) {
    assert!(b.game.send_enchant_op(&op));
    b.frame(FrameInput::default());
    b.beats(20).unwrap();
    b.settle().unwrap();
}

fn inscribe(b: &mut Stepper, slot: usize) {
    let table_pos = cell(b, TABLE);
    send(
        b,
        EnchantOp::Inscribe {
            table_pos,
            slot: slot as u16,
            route_index: 0,
            world_seed: 0,
        },
    );
}

fn entries(b: &Stepper, slot: usize) -> Vec<String> {
    let stack = b.inv.inv.get(slot).expect("镐还在原格");
    let data = b.items.enchant_data(stack).unwrap();
    data.map(|d| d.entries.iter().map(|e| e.id.clone()).collect())
        .unwrap_or_default()
}

#[test]
fn inscribing_at_the_table_is_settled_by_the_server() {
    let mut w = world(2026);
    let b = &mut w.bench;
    earn(b, 15);
    let slot = prepare(b);
    let offer = offers(b, slot)[0].clone();
    // 没有共鸣方块时是一阶：十五点历练、一份触媒。
    assert_eq!((offer.xp_cost, offer.catalyst_count), (15, 1));
    let catalyst = mw_play::catalyst_item(offer.catalyst_lineage);
    let (xp, held) = (b.game.player_progress().xp, b.count(catalyst));

    inscribe(b, slot);

    let stack = b.inv.inv.get(slot).expect("镐还在原格");
    let got = b.items.enchant_data(stack).unwrap().expect("带上了词条");
    assert_eq!(got.entries, offer.entries, "结算结果应与预览一致");
    assert_eq!(b.game.player_progress().xp, xp - 15);
    assert_eq!(b.count(catalyst), held - 1);
}

#[test]
fn retuning_at_the_table_charges_and_rerolls_on_the_server() {
    let mut w = world(2026);
    let b = &mut w.bench;
    earn(b, 10);
    let slot = prepare(b);
    let before = offers(b, slot);
    let (xp, quartz) = (b.game.player_progress().xp, b.count("quartz"));

    let table_pos = cell(b, TABLE);
    send(b, EnchantOp::Retune { table_pos });

    // 重铸固定十点历练、一块石英。
    assert_eq!(b.game.player_progress().xp, xp - 10);
    assert_eq!(b.count("quartz"), quartz - 1);
    assert_ne!(offers(b, slot), before, "换了一组候选");
}

#[test]
fn cleansing_at_the_basin_is_settled_by_the_server() {
    let mut w = world(2026);
    let b = &mut w.bench;
    earn(b, 15);
    let slot = prepare(b);
    inscribe(b, slot);
    let had = entries(b, slot);
    assert!(!had.is_empty(), "先铭刻上");
    b.set([2, 0, 1], "base:disenchant_basin").unwrap();
    b.beats(10).unwrap();
    let xp = b.game.player_progress().xp;

    let basin_pos = cell(b, [2, 0, 1]);
    send(
        b,
        EnchantOp::Cleanse {
            basin_pos,
            slot: slot as u16,
            entry_id: had[0].clone(),
        },
    );

    assert!(!entries(b, slot).contains(&had[0]), "词条被洗掉");
    // 一级词条值十六点历练，净洗返还一半。
    assert_eq!(b.game.player_progress().xp, xp + 8);
}
