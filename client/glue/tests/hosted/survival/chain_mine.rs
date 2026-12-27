//! 按住连锁键挖掘：客户端只报点中的格子，带出哪些由进程内服务决定（#4847）。
use crate::common::view;
use crate::world;
use mw_net_glue::Stepper;
use mw_network::authority::{create_world_with, NewWorldSpec};
use mw_play::ChainRules;
use mw_play::Edition;
use mw_player::FrameInput;
use mw_world::AIR;

fn arm(b: &mut Stepper, rules: ChainRules) {
    b.net.set_chain_rules(rules).unwrap();
    b.game.set_chain_rules(rules);
    b.game.set_chain_held(true);
}

fn lay(b: &mut Stepper, len: i32, block: &str) {
    for x in 1..=len {
        b.set([x, -1, 0], block).unwrap();
    }
    for _ in 0..10 {
        b.frame(FrameInput::default());
    }
    b.aim([1.5, -0.02, 0.5]);
}

/// 挖脚边东侧那格，再让服务端结清。返回挖之前准星旁的格数。
fn dig_first(b: &mut Stepper) -> Option<u32> {
    let at = b.at(1, -1, 0);
    let (mut frames, mut shown) = (0, None);
    while b.game.block(at) != Some(AIR) {
        assert!(frames < 2000, "挖不开");
        b.frame(FrameInput {
            attack_held: true,
            ..Default::default()
        });
        shown = b.game.chain_preview().or(shown);
        frames += 1;
    }
    b.frame(FrameInput::default());
    b.settle().unwrap();
    b.beats(20).unwrap();
    shown
}

fn left(b: &mut Stepper, len: i32) -> Vec<i32> {
    (1..=len)
        .filter(|&x| {
            let at = b.at(x, -1, 0);
            b.game.block(at) != Some(AIR)
        })
        .collect()
}

#[test]
fn held_key_takes_the_connected_run_up_to_the_limit() {
    let mut w = world(2026);
    let b = &mut w.bench;
    arm(
        b,
        ChainRules {
            limit: 4,
            ..ChainRules::ON
        },
    );
    lay(b, 6, "base:dirt");
    // 斜向挨着第一格的也算相连。
    b.set([2, -2, 1], "base:dirt").unwrap();
    let shown = dig_first(b);
    assert_eq!(shown, Some(4));
    let diagonal = b.at(2, -2, 1);
    let stayed = left(b, 6);
    let taken = 6 - stayed.len() + usize::from(b.game.block(diagonal) == Some(AIR));
    assert_eq!(taken, 4, "剩下 {stayed:?}");
}

#[test]
fn the_server_ignores_the_key_while_the_rule_is_off() {
    let mut w = world(2026);
    let b = &mut w.bench;
    // 画面这边以为开着，服务端没开：只挖掉点中的一格。
    b.game.set_chain_rules(ChainRules::ON);
    b.game.set_chain_held(true);
    lay(b, 4, "base:dirt");
    dig_first(b);
    assert_eq!(left(b, 4), vec![2, 3, 4]);
}

#[test]
fn ore_is_not_chained_with_bare_hands() {
    let mut w = world(2026);
    let b = &mut w.bench;
    arm(b, ChainRules::ON);
    lay(b, 4, "base:ore_iron");
    dig_first(b);
    assert_eq!(left(b, 4), vec![2, 3, 4]);
}

#[test]
fn a_light_world_has_it_on_without_being_told() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    let spec = NewWorldSpec {
        edition: Edition::Light,
        ..NewWorldSpec::new(2026)
    };
    create_world_with(&dir, &spec).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    b.level().unwrap();
    b.beats(40).unwrap();
    b.game.set_chain_held(true);
    lay(&mut b, 4, "base:dirt");
    dig_first(&mut b);
    assert!(left(&mut b, 4).is_empty());
}

/// 蚀钢工具自带连锁：版本没开也能按键带出，最多 9 格，每格（含点中的）多扣 1 点耐久。
#[test]
fn a_decay_steel_tool_chains_nine_cells_on_its_own() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.command("/give decay_steel_shovel_t4 1".into(), |b| {
        b.inv.held().is_some()
    })
    .unwrap();
    b.game.set_chain_held(true);
    lay(b, 12, "base:dirt");
    let shown = dig_first(b);
    assert_eq!(shown, Some(9));
    assert_eq!(left(b, 12), vec![10, 11, 12]);
    let held = b.inv.held().unwrap();
    let (rest, max) = b.items.tool_durability(held).unwrap();
    assert_eq!(max - rest, 18);
}
