//! 取水机贴着水源，经流体管灌进储罐，四个走向和向上（#3699）。
use super::machine_kit::{order, CONFIGURE};
use super::moving_kit::{reopen, DIRS};
use crate::kit::run_ms;
use crate::world;
use mw_factory_host::TankWindow;

/// `dir` 是水走的方向；箭头序号：+x、-x、+y、-y、+z、-z。
fn pump(dir: [i32; 3], arrow: u32, reload: bool) {
    let mut w = world(7);
    let b = &mut w.bench;
    let base = [2, 2, 2];
    let cell = |k: i32| [0, 1, 2].map(|i| base[i] + dir[i] * k);
    // 水源除了朝取水机的一面都用石头围住。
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
        let at = b.at(p[0], p[1], p[2]);
        order(b, at, CONFIGURE, &format!("arrow:{arrow}"), 1);
    }
    if reload {
        run_ms(b, 2_000);
        w = reopen(w);
    }
    let b = &mut w.bench;
    run_ms(b, 30_000);
    let p = cell(2);
    let at = b.at(p[0], p[1], p[2]);
    let data = b.machine(at).unwrap().expect("储罐窗口");
    let (_, inner) = mw_play::LockWindow::window(&data).unwrap();
    let tank = TankWindow::decode(inner).unwrap();
    assert_eq!(tank.cells[0].fluid.as_deref(), Some("water"), "{dir:?}");
    assert!(tank.total() > 0, "{dir:?} 储罐里应当有水");
}

fn every_way(reload: bool) {
    for (dir, arrow) in DIRS.into_iter().zip([4, 1, 5, 0]) {
        pump(dir, arrow, reload);
    }
    pump([0, 1, 0], 2, reload);
}

#[test]
fn water_pumps_fill_a_tank_in_each_direction() {
    every_way(false);
}
#[test]
fn reopened_water_pumps_keep_filling_in_each_direction() {
    every_way(true);
}
