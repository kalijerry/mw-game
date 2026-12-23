//! 拆掉有液体的储罐时，服务端交出洒掉的液体（位置、种类与毫升数），且只交一次（#3696）。
use super::machine_kit::{order, CONFIGURE};
use super::moving_kit::reopen;
use crate::kit::run_ms;
use crate::world;
use mw_factory_host::TankWindow;

/// 用取水机灌满一段储罐，断开管线隔离出确定的存量，再拆掉储罐并存盘重开。
#[test]
fn breaking_a_filled_tank_hands_out_its_spilled_fluid_once() {
    let mut w = world(7);
    let b = &mut w.bench;
    let base = [2, 2, 2];
    let cell = |k: i32| [base[0] + k, base[1], base[2]];
    let water = cell(-2);
    for axis in 0..3 {
        for step in [-1, 1] {
            let mut n = water;
            n[axis] += step;
            if n != cell(-1) && !(axis == 1 && step == 1) {
                b.set(n, "base:stone").unwrap();
            }
        }
    }
    b.set(water, "base:water").unwrap();
    b.set(cell(-1), "base:water_pump_t0").unwrap();
    b.set(cell(0), "base:fluid_pipe_t0").unwrap();
    b.set(cell(1), "base:fluid_pipe_t0").unwrap();
    b.set(cell(2), "base:tank").unwrap();
    b.beats(5).unwrap();
    for k in 0..=1 {
        let p = cell(k);
        order(b, b.at(p[0], p[1], p[2]), CONFIGURE, "arrow:0", 1);
    }
    run_ms(b, 30_000);
    // 先拆掉贴着储罐的流体管并推进，确保储罐里不再有入流。
    b.set(cell(1), "base:air").unwrap();
    b.beats(5).unwrap();
    let tank_rel = cell(2);
    let tank_at = b.at(tank_rel[0], tank_rel[1], tank_rel[2]);
    let data = b.machine(tank_at).unwrap().expect("储罐窗口");
    let (_, inner) = mw_play::LockWindow::window(&data).unwrap();
    let tank = TankWindow::decode(inner).unwrap();
    let held = tank.total();
    assert_eq!(tank.cells[0].fluid.as_deref(), Some("water"));
    assert!(held > 0, "拆罐前罐里应有水");

    // 拆罐前清空此前拆管可能产生的洒出记录，只核对本次拆罐。
    let _ = b.net.take_spilled_fluids().unwrap();
    b.set(tank_rel, "base:air").unwrap();
    b.beats(3).unwrap();
    b.net.save(&w.dir).unwrap();

    let spilled = b.net.take_spilled_fluids().unwrap();
    let water_spilled: u64 = spilled
        .iter()
        .filter(|s| s.pos == [tank_at.x, tank_at.y, tank_at.z] && s.key.as_deref() == Some("water"))
        .map(|s| u64::from(s.ml))
        .sum();
    assert_eq!(water_spilled, held, "洒出量应等于拆前存量：{spilled:?}");
    assert!(
        b.net.take_spilled_fluids().unwrap().is_empty(),
        "同一批洒出只能取走一次"
    );

    let mut w = reopen(w);
    assert!(w.bench.net.take_spilled_fluids().unwrap().is_empty());
    assert!(w.bench.machine(tank_at).unwrap().is_none());
}
