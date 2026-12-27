//! 控制台看加工机器：停一台机器后按原因列出它，信号口的强度跟着变。

mod circuit_rig;

use circuit_rig::*;
use mw_circuit::{Cell, Piece};
use mw_mod_machine::{MachineOverview, MachineStall};
use mw_world::{BlockPos, BlockRegistry, AIR};

const DESK: BlockPos = BlockPos::new(8, 4, 8);
/// 控制台顶上的一段线。
const WIRE: Cell = [8, 5, 8];

fn run(r: &mut Rig, ms: u64) {
    for _ in 0..ms / 50 {
        r.step(50);
        let edits = r.factory.take_block_edits(&r.world);
        assert!(edits.is_empty());
    }
}

fn view(r: &Rig) -> MachineOverview {
    r.factory
        .machine_overview(&r.world, DESK, |_| true)
        .unwrap()
}

#[test]
fn a_stopped_machine_is_listed_by_reason_and_raises_the_signal() {
    let mut r = Rig::open();
    let mut reg = mw_world::Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    let desk = reg.lookup("base:control_console").unwrap();
    assert_eq!(r.factory.machine_overview(&r.world, DESK, |_| true), None);
    r.world.set_block(DESK, desk);
    r.feed();
    r.part(WIRE, Piece::Wire(0));
    run(&mut r, 2_000);
    let v = view(&r);
    assert_eq!((v.running, v.total, v.idle), (1, 1, vec![]));
    assert_eq!(r.circuit.level(WIRE), 0);

    // 剪掉电缆，粉碎机没电。
    r.world.set_block(CABLE, AIR);
    r.feed();
    run(&mut r, 3_000);
    let v = view(&r);
    assert_eq!((v.running, v.total), (0, 1));
    assert_eq!(v.idle, [(MachineStall::NoPower, 1, CRUSHER)]);
    assert!(r.circuit.level(WIRE) > 0, "停工时控制台出信号");
    let hidden = r.factory.machine_overview(&r.world, DESK, |_| false);
    assert_eq!(hidden.unwrap(), MachineOverview::default());
}
