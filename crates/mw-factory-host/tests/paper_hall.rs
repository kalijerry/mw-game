//! 造纸厂：原木进、纸出；黑液回收让开局那点白液多煮两锅；纸机排没排成直线。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::{machine_bodies::hulls, Machine};
use mw_mod_plant::Stall;
use mw_world::{coord, BlockPos, Chunk, AIR, CHUNK_SIZE};

const TERMINAL: BlockPos = BlockPos::new(2, 2, 12);
const FLUIDS: [&str; 4] = ["white_liquor", "water", "steam", "oxygen"];
/// 只进蒸煮、洗浆、氧漂和抄纸：没有回收。
const OPEN: [&str; 14] = [
    "plant_control",
    "paper_chipper_t5",
    "paper_digester_t5",
    "plant_power",
    "plant_pump",
    "paper_washer_t5",
    "paper_bleach_oxygen_t5",
    "plant_control",
    "paper_former_t5",
    "plant_power",
    "paper_press_t5",
    "plant_pump",
    "paper_dryer_fast_t5",
    "plant_control",
];
/// 接在后面的黑液回收圈。
const RECOVERY: [&str; 8] = [
    "paper_evaporator_t5",
    "plant_power",
    "paper_recovery_boiler_t5",
    "plant_pump",
    "paper_causticizer_t5",
    "plant_control",
    "paper_lime_kiln_t5",
    "plant_power",
];

struct Mill {
    hall: Hall,
    taps: Vec<BlockPos>,
    drains: Vec<BlockPos>,
    out: BlockPos,
}

/// 设备按 `row` 从西往东摆在北侧；`shift` 那台往南错开两格。
fn raise(row: &[&str], shift: &str) -> Mill {
    let mut hall = Hall::open(None);
    for (x, z) in (5..8).flat_map(|x| (0..8).map(move |z| (x, z))) {
        for y in 0..3 {
            let near = BlockPos::new(0, 0, 0).offset([x, y, z].map(|v| v * CHUNK_SIZE));
            hall.world.insert_chunk(near.chunk(), Chunk::filled(AIR));
        }
    }
    hall.world.drain_events();
    let (mut x, mut deep, mut high) = (3, 0, 0);
    for name in row {
        let hull = hulls().iter().find(|h| h.block == *name).unwrap();
        let [w, h, d] = hull.size;
        let south = if *name == shift { 2 } else { 0 };
        let at = BlockPos::new(coord(x + hull.home()[0]), 2, coord(3 + south));
        hall.put(at, name);
        (x, high, deep) = (x + w, high.max(h), deep.max(d + south));
    }
    let far = BlockPos::new(coord((x + 2).max(34)), coord(high + 3), coord(deep + 16));
    hall.shell(far, &["plant_wall", "plant_roof"]);
    let south = far.z;
    let mut next = 0;
    let mut port = |hall: &mut Hall, name: &str| {
        let at = BlockPos::new(coord(4 + 2 * next), 2, south);
        next += 1;
        hall.put(at, name);
        at
    };
    let logs = port(&mut hall, "port_item_in");
    let lime = port(&mut hall, "port_item_in");
    let taps: Vec<_> = FLUIDS
        .iter()
        .map(|_| port(&mut hall, "port_fluid_in_t3"))
        .collect();
    let drains: Vec<_> = (0..5)
        .map(|_| port(&mut hall, "port_fluid_out_t3"))
        .collect();
    let out = port(&mut hall, "port_item_out");
    for z in [5, 7, 9, 11] {
        hall.put(BlockPos::new(far.x, 2, z), "port_energy_t5");
        hall.put(BlockPos::new(far.x + 1, 2, z), "cable_t5");
        hall.put(BlockPos::new(far.x + 2, 2, z), "creative_source");
    }
    hall.put(TERMINAL, "plant_terminal_paper");
    hall.flush();
    hall.run(100);
    for (at, key, n) in [(logs, "log", 16), (lime, "quicklime", 4)] {
        let id = hall.item(key);
        let put = |m: &mut Machine| m.input.insert(id, n);
        assert_eq!(hall.state.industry.with_machine(at, put), Some(n), "{key}");
    }
    let mut mill = Mill {
        hall,
        taps,
        drains,
        out,
    };
    // 开局白液只够煮两锅。
    mill.fill(0, 4_000);
    mill
}

impl Mill {
    fn fill(&mut self, tap: usize, ml: u32) {
        let id = self.hall.state.industry.shop.fluid_id(FLUIDS[tap]).unwrap();
        let fill = |m: &mut Machine| {
            let mut tank = m.tanks_in[0].write().unwrap();
            let room = tank.space().min(ml);
            tank.fill(id, room).unwrap_or(0)
        };
        self.hall.state.industry.with_machine(self.taps[tap], fill);
    }

    /// 跑一段时间，期间补水、汽、氧，把排出口抽空。
    fn work(&mut self) {
        for _ in 0..80 {
            for tap in 1..FLUIDS.len() {
                self.fill(tap, 8_000);
            }
            for &port in &self.drains {
                let empty = |machine: &mut Machine| {
                    for tank in &machine.tanks_out {
                        tank.write().unwrap().drain(u32::MAX);
                    }
                };
                self.hall.state.industry.with_machine(port, empty);
            }
            self.hall.run(10_000);
        }
    }

    fn paper(&self) -> u32 {
        self.hall.output(self.out, "paper")
    }
}

/// 不回收只煮得动两锅；接上回收圈，同样的白液煮得更多。
#[test]
fn black_liquor_recovery_stretches_the_alkali() {
    let mut open = raise(&OPEN, "");
    open.work();
    let view = open.hall.state.plant_view(open.hall.at(TERMINAL)).unwrap();
    assert!(view.formed, "{view:?}");
    let without = open.paper();
    let row: Vec<_> = OPEN.iter().chain(&RECOVERY).copied().collect();
    let mut closed = raise(&row, "");
    closed.work();
    let view = closed.hall.state.plant_view(closed.hall.at(TERMINAL));
    assert!(
        without > 0 && closed.paper() > without,
        "{without} {view:?}"
    );
}

/// 压榨部错出直线：停着并报原因，纸出不来。
#[test]
fn a_press_out_of_line_stops_the_paper_machine() {
    let mut mill = raise(&OPEN, "paper_press_t5");
    mill.work();
    let view = mill.hall.state.plant_view(mill.hall.at(TERMINAL)).unwrap();
    assert_eq!(view.stall, Some(Stall::OffLane), "{view:?}");
    assert_eq!(mill.paper(), 0);
}
