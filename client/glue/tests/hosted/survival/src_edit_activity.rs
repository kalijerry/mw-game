//! 挖掘计入饮食消耗：只算生存里服务端认下的破坏。创造和被拒的挖掘不算。
use super::src_edit_containers::{stored, try_break, worn_pick};
use crate::{creative, world, World};
use mw_net_glue::{Stepper, Window};
use mw_play::Mode;
use mw_player::FrameInput;
use mw_save::{DirStore, Reader, StateStore};
use mw_ui::slot_ops::{SlotOp, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::Registry;
use std::path::Path;

/// 挖一块方块记的消耗（微点），见 `mw_diet::ExhaustionRates`。
const PER_BLOCK: u32 = 5_000;

/// 存档里唯一一名玩家尚未扣减的消耗余量（微点）。
fn exhaustion_on_disk(dir: &Path) -> u32 {
    let mut store = DirStore::open_readonly(dir, &Registry::new()).unwrap();
    let index = store.read_state("authority-diet-index").unwrap().unwrap();
    let mut r = Reader::new(&index);
    assert_eq!((r.u8().unwrap(), r.u32().unwrap()), (1, 1));
    let id = r.u64().unwrap();
    let shard = store.read_state(&format!("authority-diet-{id}")).unwrap();
    let shard = shard.unwrap();
    let mut r = Reader::new(&shard);
    r.u8().unwrap();
    r.u64().unwrap();
    r.u64().unwrap();
    let text = std::str::from_utf8(r.bytes().unwrap()).unwrap();
    // 没有余量也没有别的记录时只有两列。
    let Some((_, hex)) = text.split_once("v1:") else {
        return 0;
    };
    let raw: Vec<u8> = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    let mut r = Reader::new(&raw);
    r.bytes().unwrap();
    // 版本、饱食、饱和度（4 字节）、消耗余量（4 字节）。
    let hunger = r.bytes().unwrap();
    u32::from_le_bytes(hunger[6..10].try_into().unwrap())
}

fn select(b: &mut Stepper, slot: usize) {
    b.frame(FrameInput {
        slot_key: Some(slot),
        ..Default::default()
    });
    b.settle().unwrap();
}

#[test]
fn only_accepted_survival_breaks_cost_exhaustion() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(7);
    // 创造里挖掉一块：不算。
    creative(&mut b);
    b.set([2, 0, 0], "base:stone").unwrap();
    b.aim([2.05, 0.5, 0.5]);
    b.dig([2, 0, 0]).unwrap();
    b.command("/gamemode survival".into(), |_| true).unwrap();
    b.mode = Mode::Survival;
    b.beats(5).unwrap();

    // 持工具挖一块：加一。
    let worn = worn_pick(&mut b, 1);

    // 空手挖一块：再加一。
    let empty = (0..9).find(|&i| b.inv.inv.get(i).is_none()).unwrap();
    select(&mut b, empty);
    b.set([2, 0, 0], "base:dirt").unwrap();
    b.aim([2.05, 0.5, 0.5]);
    b.dig([2, 0, 0]).unwrap();

    // 箱子里有带数据的工具、背包全满：挖不掉，不算。
    b.set([-2, 0, 0], "base:chest").unwrap();
    let at = b.at(-2, 0, 0);
    let from = (0..b.inv.inv.len())
        .find(|&i| b.inv.inv.get(i) == Some(worn))
        .unwrap();
    let put = SlotOp {
        region: Region::Player,
        kind: KIND_QUICK,
        slot: from as u16,
        slot2: 0,
        button: 0,
        count: 1,
    };
    b.slots(Window::Container([at.x, at.y, at.z]), &[put])
        .unwrap();
    b.until("镐离开背包", |b| b.count("wooden_pick") == 0)
        .unwrap();
    // 泥土可能已经吸回背包占了一格，按实际空格数塞满。
    let slots = b.inv.inv.slots().iter().chain(b.inv.pack.slots());
    let free = slots.filter(|s| s.is_none()).count() as u32;
    b.command(format!("/give iron_pick {free}"), |b| {
        b.count("iron_pick") == free
    })
    .unwrap();
    b.aim([-1.05, 0.5, 0.5]);
    assert!(try_break(&mut b).is_err());
    assert_eq!(stored(&mut b, at, false, worn), 1);
    assert_eq!(b.game.block(at), Some(b.block_id("base:chest")));

    b.beats(40).unwrap();
    b.close(&dir).unwrap();
    assert_eq!(exhaustion_on_disk(&dir), 2 * PER_BLOCK);
}
