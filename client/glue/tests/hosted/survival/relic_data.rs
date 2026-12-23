//! 带附加数据的工具经箱子、遗物箱和重开存档后数据不变（原单机用例，#3351）。
use crate::{view, world, World};
use mw_items::ItemStack;
use mw_net_glue::{Stepper, Window};
use mw_play::RemoteCmd;
use mw_player::FrameInput;
use mw_ui::slot_ops::{SlotOp, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::{BlockPos, AIR};

/// 挖一块不掉落的矿，只磨手里的工具。
fn mine(b: &mut Stepper) {
    b.set([1, -1, 0], "base:ore_iron").unwrap();
    for _ in 0..10 {
        b.frame(FrameInput::default());
    }
    b.aim([1.5, -0.02, 0.5]);
    b.dig([1, -1, 0]).unwrap();
    b.beats(5).unwrap();
}

/// 已损耗的耐久。
fn worn(b: &Stepper, s: ItemStack) -> u32 {
    let (left, max) = b.items.tool_durability(s).expect("应是工具");
    max - left
}

/// 服务端记着的 `at` 处容器各格。
fn stored(b: &mut Stepper, at: BlockPos) -> Vec<Option<ItemStack>> {
    b.sync(at).unwrap();
    let data = b.chest(at).unwrap().expect("那里应是容器");
    b.game.install_remote_chest(at, &data).unwrap();
    let chest = b.game.chest_at(at).expect("那里应是箱子");
    let slots = chest.read().unwrap().slots().to_vec();
    slots
}

fn quick(region: Region, slot: usize) -> SlotOp {
    SlotOp {
        region,
        kind: KIND_QUICK,
        slot: slot as u16,
        slot2: 0,
        button: 0,
        count: 1,
    }
}

#[test]
fn item_data_survives_the_chest_the_death_relic_and_reload() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(7);
    b.command("/give wooden_pick 3".into(), |b| {
        b.count("wooden_pick") == 3
    })
    .unwrap();
    let pick = b.items.id("wooden_pick").unwrap();
    // 三把镐分别磨掉 1、2、3 点。
    for i in 0..3 {
        b.frame(FrameInput {
            slot_key: Some(i),
            ..Default::default()
        });
        b.settle().unwrap();
        for _ in 0..=i {
            mine(&mut b);
        }
        let want = i as u32 + 1;
        b.until("耐久减少", |b| {
            b.inv.inv.get(i).is_some_and(|s| worn(b, s) == want)
        })
        .unwrap();
    }

    b.set([1, 0, -1], "base:chest").unwrap();
    let chest = b.at(1, 0, -1);
    let window = |p: BlockPos| Window::Container([p.x, p.y, p.z]);
    b.slots(window(chest), &[quick(Region::Player, 0)]).unwrap();
    // 装着带数据物品的箱子不能直接换掉。
    let replies = b.net.replies.len();
    let line = format!("/setblock {} {} {} base:air", chest.x, chest.y, chest.z);
    b.command(line, |b| b.net.replies.len() > replies).unwrap();
    assert!(!b.net.replies.last().unwrap().0, "非空容器不应被换掉");
    b.sync(chest).unwrap();
    assert_ne!(b.game.block(chest), Some(AIR));

    b.command("/kill".into(), |b| b.net.died.is_some()).unwrap();
    let relic = b.net.died.take().unwrap().1.expect("应放下遗物箱");
    b.until("背包清空", |b| {
        b.inv.inv.slots().iter().all(Option::is_none)
    })
    .unwrap();
    b.net.command(RemoteCmd::Respawn).expect("重生命令");
    b.settle().unwrap();
    b.beats(10).unwrap();
    b.close(&dir).unwrap();

    let mut b = Stepper::open(&dir, view()).unwrap();
    b.beats(10).unwrap();
    let inside: Vec<_> = stored(&mut b, chest).into_iter().flatten().collect();
    assert_eq!(inside.len(), 1);
    assert_eq!((inside[0].item, worn(&b, inside[0])), (pick, 1));

    let picks: Vec<_> = stored(&mut b, relic)
        .into_iter()
        .enumerate()
        .filter_map(|(i, s)| s.filter(|s| s.item == pick).map(|s| (i, s)))
        .collect();
    let mut wear: Vec<_> = picks.iter().map(|p| worn(&b, p.1)).collect();
    wear.sort_unstable();
    assert_eq!(wear, [2, 3]);
    // 遗物箱里除了镐没有别的东西（挖矿不掉落）。
    for (slot, stack) in picks {
        b.slots(window(relic), &[quick(Region::Machine, slot)])
            .unwrap();
        let data = stack.data;
        b.until("取回背包", |b| {
            let slots = b.inv.inv.slots();
            slots
                .iter()
                .flatten()
                .any(|s| s.item == pick && s.data == data)
        })
        .unwrap();
    }
    b.close(&dir).unwrap();

    let mut b = Stepper::open(&dir, view()).unwrap();
    b.beats(10).unwrap();
    assert!(stored(&mut b, relic).iter().all(Option::is_none));
}
