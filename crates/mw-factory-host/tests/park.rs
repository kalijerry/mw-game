//! 园区管廊走工厂宿主：进口站进、出口站出，损失随摆法变，气柜和放空，存档。

mod hall_kit;

use hall_kit::Hall;
use mw_factory_host::ParkPart;
use mw_save::DirStore;
use mw_world::{BlockPos, Chunk, ChunkPos, AIR};

const INLET: BlockPos = BlockPos::new(0, 8, 8);

fn open(store: Option<&mut DirStore>) -> Hall {
    let mut hall = Hall::open(store);
    for x in -2..=6 {
        for (y, z) in (0..2).flat_map(|y| (-2..=2).map(move |z| (y, z))) {
            hall.world
                .insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(AIR));
        }
    }
    hall
}

/// 进口站、`len` 格 `pipe`、出口站，摆成一条直线；返回出口站位置。
fn line(hall: &mut Hall, pipe: &str, len: i64) -> BlockPos {
    hall.put(INLET, "park_inlet");
    for x in 1..=len {
        hall.put(INLET.offset([x as i32, 0, 0]), pipe);
    }
    let outlet = INLET.offset([len as i32 + 1, 0, 0]);
    hall.put(outlet, "park_outlet");
    outlet
}

fn power(hall: &mut Hall, at: BlockPos) {
    hall.put(at.offset([0, 0, 1]), "cable_t4");
    hall.put(at.offset([0, 0, 2]), "creative_source");
}

fn fluid(hall: &Hall, key: &str) -> u32 {
    let found = (0..2_000).find(|&id| hall.state.industry.fluid_key(id) == Some(key));
    found.unwrap_or_else(|| panic!("没有流体 {key}"))
}

/// 像普通管道那样往 `at` 的第 `tank` 个进罐里灌。
fn pour(hall: &mut Hall, at: BlockPos, tank: usize, key: &str, ml: u32) {
    let id = fluid(hall, key);
    let fill = |m: &mut mw_machine::Machine| m.tanks_in[tank].write().unwrap().fill(id, ml);
    let got = hall.state.industry.with_machine(at, fill);
    assert_eq!(got.unwrap().unwrap(), ml, "{key} 灌不进去");
}

/// 出罐里现在有多少。
fn out(hall: &mut Hall, at: BlockPos, tank: usize) -> u32 {
    let read = |m: &mut mw_machine::Machine| m.tanks_out[tank].read().unwrap().amount();
    hall.state.industry.with_machine(at, read).unwrap()
}

#[test]
fn a_short_lagged_run_delivers_more_than_a_long_bare_one() {
    let run = |pipe, len| {
        let mut hall = open(None);
        let outlet = line(&mut hall, pipe, len);
        hall.run(100);
        pour(&mut hall, INLET, 0, "steam", 1_000);
        hall.run(1_000);
        out(&mut hall, outlet, 0)
    };
    let good = run("park_pipe_lagged", 10);
    let bad = run("park_pipe", 60);
    assert_eq!((good, bad), (996, 880));
}

#[test]
fn the_ledger_priority_and_fluids_survive_a_save() {
    let mut hall = open(None);
    let outlet = line(&mut hall, "park_pipe_lagged", 10);
    hall.run(100);
    hall.state.press_site(outlet, "park_priority").unwrap();
    pour(&mut hall, INLET, 0, "coal_gas", 1_000);
    hall.run(1_000);
    let view = hall.state.park_view(outlet).unwrap();
    assert_eq!((view.part, view.priority), (ParkPart::Outlet, 2));
    assert_eq!(view.fluid.as_deref(), Some("coal_gas"));
    assert_eq!((view.moved, view.coal), (999, 1));
    let marks = hall.state.take_park_milestones();
    assert!(marks.contains(&"gas"), "{marks:?}");

    let dir = std::env::temp_dir().join(format!("mw-park-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = DirStore::create(&dir, &hall.reg, Default::default()).unwrap();
    assert!(hall.state.save_domains(&mut store).is_empty());
    let now = hall.state.industry.now_ms();
    let mut again = open(Some(&mut store));
    again.state.align(now, &mut store).unwrap();
    let after = again.state.park_view(outlet).unwrap();
    assert_eq!((after.priority, after.ledger), (2, view.ledger));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_full_holder_vents_into_its_output() {
    let mut hall = open(None);
    hall.put(INLET, "park_inlet");
    for x in 1..=4 {
        hall.put(INLET.offset([x, 0, 0]), "park_main");
    }
    let outlet = INLET.offset([5, 0, 0]);
    hall.put(outlet, "gas_holder");
    hall.run(100);
    for _ in 0..8 {
        pour(&mut hall, INLET, 0, "coal_gas", 8_000);
        hall.run(2_000);
    }
    let level = hall.state.park_view(outlet).unwrap().level.unwrap();
    assert_eq!(level, (57_600, 64_000));
    assert!(out(&mut hall, outlet, 0) > 6_000, "放空的进了出罐");
}

/// 秸秆和废水走到沼气：蒸汽在换热站出热水，热水经管廊送到远处的沼气池。
#[test]
fn hot_water_reaches_the_digester_and_comes_out_as_biogas() {
    let mut hall = open(None);
    let heat = BlockPos::new(0, 8, 12);
    hall.put(heat, "heat_station");
    power(&mut hall, heat);
    hall.run(100);
    pour(&mut hall, heat, 0, "steam", 1_000);
    pour(&mut hall, heat, 1, "water", 2_000);
    hall.run(100);
    hall.run(6_000);
    assert_eq!(
        (out(&mut hall, heat, 0), out(&mut hall, heat, 1)),
        (2_000, 800)
    );

    let outlet = line(&mut hall, "park_pipe_lagged", 20);
    let digester = outlet.offset([0, 0, -1]);
    hall.put(digester, "heated_digester");
    hall.put(digester.offset([0, 0, -1]), "cable_t4");
    hall.put(digester.offset([0, 0, -2]), "creative_source");
    hall.run(100);
    // 热水从换热站接到进口站，出口站接进沼气池：两段普通管道这里直接搬。
    pour(&mut hall, INLET, 0, "hot_water", 2_000);
    hall.run(3_000);
    let got = out(&mut hall, outlet, 0);
    assert!(got >= 1_000, "{got}");
    pour(&mut hall, digester, 1, "hot_water", 1_000);
    pour(&mut hall, digester, 0, "waste_water", 1_000);
    let straw = hall.item("straw");
    let put = |m: &mut mw_machine::Machine| m.input.insert(straw, 8);
    assert_eq!(hall.state.industry.with_machine(digester, put), Some(8));
    hall.run(20_000);
    assert_eq!(out(&mut hall, digester, 0), 2_000);
}

#[test]
fn the_back_pressure_turbine_passes_on_low_pressure_steam() {
    let mut hall = open(None);
    let turbine = BlockPos::new(0, 8, 8);
    hall.put(turbine, "back_pressure_turbine");
    hall.put(turbine.offset([1, 0, 0]), "cable_t4");
    hall.put(turbine.offset([2, 0, 0]), "battery_t3");
    hall.run(100);
    pour(&mut hall, turbine, 0, "hp_steam", 2_000);
    hall.run(20_000);
    assert_eq!(out(&mut hall, turbine, 0), 2_000);
}
