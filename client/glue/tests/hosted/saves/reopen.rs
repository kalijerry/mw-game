//! 关掉服务再开：人站的位置、机器里的料和燃料都还在，下落到一半的沙接着落。
use crate::{view, world, World};
use mw_factory_host::MachineWindow;
use mw_net_glue::Stepper;
use mw_world::BlockPos;

/// 机器窗口命令：放进输入口、给发电机加燃料。
const INSERT: u8 = 0;
const FUEL: u8 = 1;

/// 机器里的原料和发电机读数。
type Stock = (Vec<(String, u32)>, Option<(u64, u64)>);

/// 机器里的东西：输入口的料和油箱里的燃料。
fn stock(b: &mut Stepper, at: BlockPos) -> Stock {
    let data = b.machine(at).unwrap().expect("那里是机器");
    let w = MachineWindow::decode(&data).unwrap();
    (w.inputs, w.generator.map(|g| g.fuel))
}

#[test]
fn position_machine_stock_and_fuel_survive_reopen() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    let machines = [
        ([2, 0, 0], "base:press", INSERT, "stone", 7),
        ([-2, 0, 0], "base:generator", FUEL, "coal", 3),
    ];
    let mut before = Vec::new();
    for (rel, block, kind, item, count) in machines {
        b.set(rel, block).unwrap();
        b.beats(3).unwrap();
        b.hold(item, count).unwrap();
        let at = b.at(rel[0], rel[1], rel[2]);
        let empty = stock(&mut b, at);
        b.net.factory([at.x, at.y, at.z], kind, item, count);
        b.until("料进了机器", |b| b.count(item) == 0).unwrap();
        let full = stock(&mut b, at);
        assert_ne!(full, empty, "{block}");
        before.push((at, full));
    }
    let stood = b.game.player().body.pos;

    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    assert!(
        b.game.player().body.pos.distance(stood) < 0.01,
        "回到离开时的位置"
    );
    for (at, kept) in before {
        b.until("区块", |b| b.game.block(at).is_some()).unwrap();
        assert_eq!(stock(&mut b, at), kept);
    }
}

#[test]
fn sand_caught_in_mid_air_lands_after_reopen() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(7);
    let (air, floor) = (b.at(2, 5, 0), b.at(2, 0, 0));
    for dy in 0..6 {
        b.set([2, dy, 0], "base:air").unwrap();
    }
    b.set([2, 5, 0], "base:sand").unwrap();
    // 只走几拍：沙离开了原来的格子，还没落地。
    b.beats(3).unwrap();
    b.sync(air).unwrap();
    for dy in [0, 5] {
        assert_eq!(b.game.block(b.at(2, dy, 0)), Some(mw_world::AIR));
    }
    b.close(&dir).unwrap();

    let mut b = Stepper::open(&dir, view()).unwrap();
    let sand = b.block_id("base:sand");
    b.beats_until("沙落到地上", 200, |b| {
        b.game.block(floor) == Some(sand)
    })
    .unwrap();
    assert_eq!(b.game.block(air), Some(mw_world::AIR));
}
