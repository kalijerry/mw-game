//! 信号电路与工厂在服务端互通：自振电路反复开关粉碎机，崩溃重放得到与现场一样的机器，重放后接着跑也一样。

use super::domain_tests::{host_state_with, plan, registry, POS};
use super::FactoryHost;
use crate::authority::circuit::CircuitHost;
use crate::authority::handoff::HandoffLog;
use crate::authority::handoff_replay::recover;
use crate::authority::pack_wire;
use crate::authority::state::{refresh_publications, AuthorityState};
use mw_factory_host::{cover_item, CoverWant};
use mw_runtime::MemoryStore;
use mw_world::{BlockPos, BlockRegistry};

const GEN: BlockPos = BlockPos::new(0, 1, 1);
const TOP: u8 = 2;

const LINE: [(&str, BlockPos); 12] = [
    ("base:generator", GEN),
    ("base:cable", BlockPos::new(1, 1, 1)),
    // 反相器和 8 步延时首尾相接，约 0.9 秒一个来回。
    ("base:signal_inverter:west", BlockPos::new(5, 2, 1)),
    ("base:signal_delay_8:west", BlockPos::new(6, 2, 1)),
    ("base:signal_wire", BlockPos::new(7, 2, 1)),
    ("base:signal_wire", BlockPos::new(7, 2, 2)),
    ("base:signal_wire", BlockPos::new(6, 2, 2)),
    ("base:signal_wire", BlockPos::new(5, 2, 2)),
    ("base:signal_wire", BlockPos::new(4, 2, 2)),
    ("base:signal_wire", BlockPos::new(4, 2, 1)),
    ("base:signal_wire", BlockPos::new(3, 2, 1)),
    ("base:signal_wire", BlockPos::new(2, 2, 1)),
];

fn state() -> AuthorityState {
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    let host = FactoryHost::open(&registry(), items, &recipes, 1, None, 0).expect("factory");
    let mut st = host_state_with(Some(host), &LINE);
    let names: Vec<String> = {
        let reg = registry();
        let name = |i| reg.def(mw_world::BlockId(i as u32)).unwrap().name.clone();
        (0..reg.len()).map(name).collect()
    };
    st.circuit = CircuitHost::open(&mut MemoryStore::default(), &names).unwrap();
    // 改一格再发布一次：区块登记为常驻，重放外观时才不用去找区块来源。
    let far = (
        BlockPos::new(15, 15, 15),
        registry().lookup("base:cable").unwrap(),
    );
    assert!(st.land_block_edits(vec![far]));
    refresh_publications(&mut st).unwrap();
    st.sync_factory().unwrap();
    let industry = &mut st.factory.as_mut().unwrap().state_mut().industry;
    assert_eq!(industry.add_fuel(GEN, "coal", 64), 64);
    let ore = industry.items().id("copper_ore").unwrap().0;
    industry.with_machine(POS, |m| m.input.insert(ore, 64));
    let spec = cover_item(TOP, Some(&CoverWant::Switch(1)));
    industry.configure(POS, &spec).unwrap();
    st
}

fn run(st: &mut AuthorityState, until: u64) {
    while st.world.now_ms() < until {
        st.step_world().unwrap();
        st.step_circuit().unwrap();
        st.step_factory().unwrap();
        st.beat_journal().unwrap();
    }
}

/// 粉碎机的成品数，与它的全部状态。
fn machine(st: &mut AuthorityState) -> (u32, String) {
    let industry = &mut st.factory.as_mut().unwrap().state_mut().industry;
    let dust = industry.items().id("copper_dust").unwrap().0;
    let read = industry.with_machine(POS, |m| {
        (m.output.count(dust), format!("{:?}", m.capture()))
    });
    read.unwrap()
}

#[test]
fn a_crash_replays_the_same_switching_and_the_circuit_takes_over_again() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = state();
    live.handoff = Some(HandoffLog::open(dir.path()).unwrap());
    run(&mut live, 20_000);
    let want = machine(&mut live);
    live.handoff.take();

    let mut back = state();
    back.handoff = Some(HandoffLog::open(dir.path()).unwrap());
    let out = recover(&mut back, 0).unwrap();
    // 每 0.9 秒两次翻转，20 秒里至少交换过三十多次。
    assert!(out.redone > 30, "{out:?}");
    assert_eq!(out.factory_ms, 20_000);
    assert_eq!(machine(&mut back), want);
    assert_eq!(back.circuit.link.rev(), live.circuit.link.rev());

    // 不开关的粉碎机同样时间里做得更多：上面比的不是一台没被管住的机器。
    let mut free = state();
    free.step_circuit().unwrap();
    let spec = cover_item(TOP, None);
    let host = free.factory.as_mut().unwrap();
    host.state_mut().industry.configure(POS, &spec).unwrap();
    run(&mut free, 20_000);
    assert!(machine(&mut free).0 > want.0);

    // 电路从存档点重新跑；工厂等世界追上，之后照样被开关。
    run(&mut back, 40_000);
    let mut starts = 0;
    let (mut last, mut was) = (true, machine(&mut back));
    for t in (40_050..=50_000).step_by(50) {
        run(&mut back, t);
        let now = machine(&mut back);
        let off = now == was;
        starts += u32::from(last && !off);
        (last, was) = (off, now);
    }
    assert!((9..=12).contains(&starts), "十秒里开了 {starts} 次");
}
