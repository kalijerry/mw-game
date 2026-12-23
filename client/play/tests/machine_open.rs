//! 放下的机器方块都登记进工业侧。右键与扳手的玩法见
//! `client/glue/tests/hosted/machine_open.rs`。
#![cfg(feature = "factory")]

mod bare;
use mw_world::BlockRegistry;

#[test]
fn every_placed_machine_block_is_registered_with_the_industry() {
    let names = ["press", "crusher", "lathe_t1"];
    let (industry, at) = bare::placed(&names);
    let reg = mw_play::default_blocks().unwrap();
    for (name, pos) in names.iter().zip(at) {
        let id = reg.lookup(&format!("base:{name}")).unwrap();
        assert!(reg.is_usable(id), "{name} 不可交互");
        assert!(industry.is_machine(pos), "{name} 没有登记到工业侧");
    }
}
