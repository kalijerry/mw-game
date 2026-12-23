//! 拆装着带数据物品的箱子、熔炉：背包放不下时整条拒绝、两边都不动，放得下时数据原样进背包。
use crate::{world, World};
use mw_items::ItemStack;
use mw_net_glue::{Stepper, Window};
use mw_player::FrameInput;
use mw_ui::slot_ops::{SlotOp, KIND_CLICK, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::{BlockPos, AIR};

/// 装带数据工具的容器，和腾背包用的备用箱子。
const BOX: [i32; 3] = [-2, 0, 0];
const SPARE: [i32; 3] = [0, 0, -2];
const ROCK: [i32; 3] = [2, 0, 0];

fn op(region: Region, kind: u8, slot: usize) -> SlotOp {
    SlotOp {
        region,
        kind,
        slot: slot as u16,
        slot2: 0,
        button: 0,
        count: 1,
    }
}

fn slot_of(b: &Stepper, stack: ItemStack) -> usize {
    (0..b.inv.inv.len())
        .find(|&i| b.inv.inv.get(i) == Some(stack))
        .expect("背包里应有这件东西")
}

/// 背包和副包里和 `stack` 完全一样（含数据）的件数。
pub(super) fn carried(b: &Stepper, stack: ItemStack) -> usize {
    let slots = b.inv.inv.slots().iter().chain(b.inv.pack.slots());
    slots.filter(|s| **s == Some(stack)).count()
}

/// 要一把新木镐挖 `digs` 块石头，返回磨损后的这把。
pub(super) fn worn_pick(b: &mut Stepper, digs: u32) -> ItemStack {
    b.hold("wooden_pick", 1).unwrap();
    let fresh = b.inv.held().expect("手上是木镐");
    let worn = b.items.damage_tool(fresh, digs).unwrap();
    for _ in 0..digs {
        b.set(ROCK, "base:stone").unwrap();
        b.aim([2.05, 0.5, 0.5]);
        b.dig(ROCK).unwrap();
    }
    b.until("镐磨损", |b| b.inv.held() == Some(worn)).unwrap();
    worn
}

/// 服务端记着的容器内容里和 `stack` 完全一样的件数。
pub(super) fn stored(b: &mut Stepper, at: BlockPos, furnace: bool, stack: ItemStack) -> usize {
    b.sync(at).unwrap();
    let data = b.chest(at).unwrap().expect("那里应是容器");
    let slots: Vec<Option<ItemStack>> = if furnace {
        b.game.install_remote_furnace(at, &data).unwrap();
        let cell = b.game.furnace_at(at).expect("那里应是熔炉");
        let f = cell.read().unwrap();
        (0..4).map(|i| f.slot(i)).collect()
    } else {
        b.game.install_remote_chest(at, &data).unwrap();
        let chest = b.game.chest_at(at).expect("那里应是箱子");
        let c = chest.read().unwrap();
        c.slots().to_vec()
    };
    slots.iter().filter(|s| **s == Some(stack)).count()
}

/// 按住左键直到发出一条挖掘请求，返回服务端认不认。
pub(super) fn try_break(b: &mut Stepper) -> Result<(), String> {
    b.settle().unwrap();
    b.net.outcomes.clear();
    for _ in 0..2000 {
        if !b.net.pending.is_empty() || !b.net.outcomes.is_empty() {
            break;
        }
        b.frame(FrameInput {
            attack_held: true,
            ..Default::default()
        });
    }
    b.frame(FrameInput::default());
    b.settle().unwrap();
    let first = b.net.outcomes.values().next().cloned();
    first.expect("应当发出过挖掘请求")
}

fn removal(block: &str, furnace: bool) {
    let World {
        bench: mut b,
        dir: _,
        _tmp,
    } = world(7);
    b.set(BOX, block).unwrap();
    b.set(SPARE, "base:chest").unwrap();
    let at = b.at(BOX[0], BOX[1], BOX[2]);
    let spare = b.at(SPARE[0], SPARE[1], SPARE[2]);
    let window = if furnace {
        Window::Furnace([at.x, at.y, at.z])
    } else {
        Window::Container([at.x, at.y, at.z])
    };
    // 两把磨损不同的镐先后放进容器（熔炉放两个原料格）。
    let picks = [1, 2].map(|digs| {
        let pick = worn_pick(&mut b, digs);
        let from = slot_of(&b, pick);
        if furnace {
            let into = digs as usize - 1;
            b.slots(window, &[op(Region::Player, KIND_CLICK, from)])
                .unwrap();
            b.slots(window, &[op(Region::Machine, KIND_CLICK, into)])
                .unwrap();
        } else {
            b.slots(window, &[op(Region::Player, KIND_QUICK, from)])
                .unwrap();
        }
        b.until("镐离开背包", |b| b.count("wooden_pick") == 0)
            .unwrap();
        pick
    });

    // 背包只剩一个空格：两把放不下，整条拒绝。
    let fill = (b.inv.inv.len() + b.inv.pack.len() - 1) as u32;
    b.command(format!("/give iron_pick {fill}"), |b| {
        b.count("iron_pick") == fill
    })
    .unwrap();
    b.aim([-1.05, 0.5, 0.5]);
    assert!(try_break(&mut b).is_err());
    b.sync(at).unwrap();
    assert_eq!(b.game.block(at), Some(b.block_id(block)));
    assert_eq!(b.count("wooden_pick"), 0, "背包一把也没进");
    for pick in picks {
        assert_eq!(stored(&mut b, at, furnace, pick), 1);
    }

    // 挪走两把铁镐腾出位置后整份进背包，数据原样。
    let filler = b.items.id("iron_pick").unwrap();
    for _ in 0..2 {
        let from = (0..b.inv.inv.len())
            .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == filler))
            .unwrap();
        let before = b.count("iron_pick");
        let window = Window::Container([spare.x, spare.y, spare.z]);
        b.slots(window, &[op(Region::Player, KIND_QUICK, from)])
            .unwrap();
        b.until("铁镐移走", |b| b.count("iron_pick") == before - 1)
            .unwrap();
    }
    b.aim([-1.05, 0.5, 0.5]);
    try_break(&mut b).unwrap();
    b.until("两把都进背包", |b| {
        picks.iter().all(|&p| carried(b, p) == 1)
    })
    .unwrap();
    b.sync(at).unwrap();
    assert_eq!(b.game.block(at), Some(AIR));
}

#[test]
fn breaking_a_chest_with_tagged_stacks_is_all_or_nothing() {
    removal("base:chest", false);
}

#[test]
fn breaking_a_furnace_with_tagged_stacks_is_all_or_nothing() {
    removal("base:furnace", true);
}
