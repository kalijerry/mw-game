//! 泄压阀：联机（新单机同一条路）上默认关着，窗口里点开后才放汽，关上就停。

use super::domain_tests::{plan, registry, POS};
use super::exec_tests::{cmd, send, state_on};
use super::*;
use mw_mod_factory::Kind;
use mw_world::{BlockRegistry, Chunk, AIR};

/// 储罐、流体管、泄压阀排成一行，阀在 [`POS`]。
fn line(
    st: &mut crate::authority::state::AuthorityState,
) -> (TerrainSnapshot, [mw_world::BlockPos; 2]) {
    let reg = registry();
    let (items, recipes) = crate::authority::pack_wire::build(&plan()).unwrap();
    st.factory = Some(FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory"));
    let pipe = mw_world::BlockPos::new(POS.x - 1, POS.y, POS.z);
    let tank = mw_world::BlockPos::new(POS.x - 2, POS.y, POS.z);
    let mut chunk = Chunk::filled(AIR);
    for (at, name) in [
        (POS, "base:steam_relief_valve_t0"),
        (pipe, "base:fluid_pipe"),
        (tank, "base:tank"),
    ] {
        chunk.set(at.local(), reg.lookup(name).unwrap());
    }
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: [(ChunkPos::new(0, 0, 0), chunk)].into(),
    };
    (snap, [tank, pipe])
}

#[test]
fn a_relief_valve_vents_only_while_opened_from_its_window() {
    let valve = registry().lookup("base:steam_relief_valve_t0").unwrap();
    let mut st = state_on(1, valve);
    let (snap, [tank, _]) = line(&mut st);
    let revs = BTreeMap::from([([0, 0, 0], 1)]);
    let host = st.factory.as_mut().unwrap();
    host.step(&snap, &revs, 0).unwrap();
    let steam = (1..200)
        .find(|&i| host.state.industry.fluid_key(i) == Some("steam"))
        .expect("steam");
    let cell = host.state.tanks.tank_at(&host.mirror, tank).unwrap();
    cell.write().unwrap().fill(steam, 12_000).unwrap();
    let level = || cell.read().unwrap().amount();
    let run = |st: &mut crate::authority::state::AuthorityState, from: u64| {
        let host = st.factory.as_mut().unwrap();
        for t in 1..=200 {
            host.step(&snap, &revs, from + t * 100).unwrap();
        }
    };
    let shown = |st: &crate::authority::state::AuthorityState| {
        let at = [POS.x, POS.y, POS.z];
        st.factory.as_ref().unwrap().window(at).unwrap().valve
    };

    // 默认关着：阀自己的进料罐灌满就停。
    run(&mut st, 0);
    assert_eq!(shown(&st), Some((0, 0, 1)));
    let at = [POS.x, POS.y, POS.z];
    let window = st.factory.as_ref().unwrap().window(at).unwrap();
    assert_eq!(window.reason, 0, "手动关阀不该报开关件停机");
    let shut = level();
    run(&mut st, 20_000);
    assert_eq!(level(), shut);

    send(&mut st, 1, &cmd(Kind::Configure, "valve:1", 1, 0)).unwrap();
    assert_eq!(shown(&st), Some((1, 0, 1)));
    run(&mut st, 40_000);
    assert!(level() < shut, "开着要放汽：{} / {shut}", level());

    send(&mut st, 2, &cmd(Kind::Configure, "valve:0", 1, 0)).unwrap();
    run(&mut st, 60_000);
    let after = level();
    run(&mut st, 80_000);
    assert_eq!(level(), after);
    // 开关型阀门只认 0 和 1。
    assert!(send(&mut st, 3, &cmd(Kind::Configure, "valve:7", 1, 0)).is_err());
}
