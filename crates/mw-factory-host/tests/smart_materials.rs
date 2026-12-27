//! 纳米碳厂和复合材料厂：从料走到成品；做梁的工位排没排成直线，热压罐整炉与混装的耗电。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::{machine_bodies::hulls, Machine};
use mw_mod_plant::Stall;
use mw_world::{coord, BlockPos, Chunk, AIR, CHUNK_SIZE};

const TERMINAL: BlockPos = BlockPos::new(2, 2, 12);

/// 一间按内容自动量尺寸的厂房：`row` 从西往东紧挨着排在北侧，出入口在南墙内侧一排。
struct Works {
    hall: Hall,
    fluids: Vec<BlockPos>,
    out: BlockPos,
}

/// `shift` 里的设备往南错开这么多格。
fn raise(
    terminal: &str,
    row: &[&str],
    items: &[(&str, u32)],
    fluids: &[(&str, u32)],
    drains: usize,
    shift: (&str, i32),
) -> Works {
    let mut hall = Hall::open(None);
    // 场地缺省只铺 80 格宽，整条复合材料线更长。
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
        let south = if *name == shift.0 { shift.1 } else { 0 };
        hall.put(
            BlockPos::new(coord(x + hull.home()[0]), 2, coord(3 + south)),
            name,
        );
        (x, high, deep) = (x + w, high.max(h), deep.max(d + south));
    }
    let far = BlockPos::new(coord(x + 2), coord(high + 3), coord(deep + 16));
    hall.shell(far, &["plant_wall", "plant_roof"]);
    for at in (3..x).step_by(2) {
        for z in [5, 9, 13] {
            hall.put(BlockPos::new(coord(at), far.y, z), "plant_filter_t3");
        }
        hall.put(BlockPos::new(coord(at), far.y, 7), "plant_exhaust");
    }
    let south = far.z;
    let wall = |i: i32| BlockPos::new(coord(4 + 2 * i), 2, south);
    let mut next = 0;
    let mut port = |hall: &mut Hall, name: &str| {
        let at = wall(next);
        next += 1;
        hall.put(at, name);
        at
    };
    let ins: Vec<_> = items
        .iter()
        .map(|_| port(&mut hall, "port_item_in"))
        .collect();
    let taps: Vec<_> = fluids
        .iter()
        .map(|_| port(&mut hall, "port_fluid_in_t3"))
        .collect();
    for _ in 0..drains {
        port(&mut hall, "port_fluid_out_t3");
    }
    let out = port(&mut hall, "port_item_out");
    for z in [5, 7, 9, 11] {
        hall.put(BlockPos::new(far.x, 2, z), "port_energy_t5");
        hall.put(BlockPos::new(far.x + 1, 2, z), "cable_t5");
        hall.put(BlockPos::new(far.x + 2, 2, z), "creative_source");
    }
    hall.put(TERMINAL, terminal);
    hall.flush();
    hall.run(100);
    for (&at, &(key, n)) in ins.iter().zip(items) {
        let id = hall.item(key);
        let put = |m: &mut Machine| m.input.insert(id, n);
        let got = hall.state.industry.with_machine(at, put);
        assert_eq!(got, Some(n), "{key}");
    }
    let mut works = Works {
        hall,
        fluids: taps,
        out,
    };
    works.fill(fluids);
    works
}

impl Works {
    fn fill(&mut self, fluids: &[(&str, u32)]) {
        for (&at, &(key, ml)) in self.fluids.iter().zip(fluids) {
            let id = self.hall.state.industry.shop.fluid_id(key).unwrap();
            let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(id, ml);
            let got = self.hall.state.industry.with_machine(at, fill);
            assert_eq!(got, Some(Ok(ml)), "{key}");
        }
    }

    fn made(&self, key: &str) -> u32 {
        self.hall.output(self.out, key)
    }
}

const NANO: [&str; 14] = [
    "plant_control",
    "nano_cvd_short_t6",
    "nano_cvd_long_t6",
    "plant_furnace",
    "nano_cvd_graphene_t6",
    "plant_power",
    "nano_wash_short_t6",
    "nano_wash_long_t6",
    "plant_pump",
    "nano_etch_t6",
    "plant_control",
    "nano_disperser_t6",
    "nano_spinner_t6",
    "plant_power",
];

/// 镍床 4 份出短管 32，酸洗回收 1 份镍粉，打成填料 32；铁床 4 份出长管 16，纺成 2 根长丝；
/// 铜箔 8 张蚀出石墨烯 8 片和铜粉 4。
#[test]
fn the_nano_hall_turns_gas_into_filler_filament_and_graphene() {
    let items = [
        ("nano_catalyst_ni", 4),
        ("nano_catalyst_fe", 4),
        ("copper_foil", 8),
        ("plate_plastic", 4),
    ];
    let fluids = [
        ("light_gas", 5_000),
        ("ethylene", 4_000),
        ("hydrochloric_acid", 2_000),
    ];
    let mut works = raise("plant_terminal_nano", &NANO, &items, &fluids, 2, ("", 0));
    works.hall.run(200_000);
    let view = works
        .hall
        .state
        .plant_view(works.hall.at(TERMINAL))
        .unwrap();
    assert!(view.formed, "{view:?}");
    assert_eq!(works.made("conductive_filler"), 32, "{view:?}");
    assert_eq!(works.made("nanotube_filament"), 2);
    assert_eq!(works.made("graphene_sheet"), 8);
    assert_eq!(
        (works.made("powder_nickel"), works.made("iron_dust")),
        (1, 1)
    );
}

/// 做梁和做板的整条线，另有一台混装罐。
const COMPOSITE: [&str; 17] = [
    "comp_prepreg_t6",
    "plant_control",
    "plant_power",
    "comp_layup_uni_t6",
    "comp_vacuum_table",
    "comp_layup_quasi_t6",
    "plant_control",
    "plant_power",
    "comp_autoclave_beam_t6",
    "comp_pressure_station",
    "comp_autoclave_panel_t6",
    "plant_control",
    "plant_power",
    "comp_trim_beam_t6",
    "plant_loader",
    "comp_trim_panel_t6",
    "plant_control",
];

fn composite(shift: (&'static str, i32)) -> Works {
    let mut row = COMPOSITE.to_vec();
    row.extend(["plant_power", "comp_ndt_beam_t6", "comp_ndt_panel_t6"]);
    // 8 束配 2 份树脂铺 8 片。两台铺层机抢预浸料，料给足两边都开得了工。
    // 一个进料口一种料最多 64，碳纤维束分三个口。
    let items = [
        ("carbon_tow", 64),
        ("carbon_tow", 64),
        ("carbon_tow", 64),
        ("epoxy_resin", 48),
        ("polyimide_film", 32),
    ];
    raise(
        "plant_terminal_composite",
        &row,
        &items,
        &[("nitrogen", 6_000), ("nitrogen", 6_000)],
        0,
        shift,
    )
}

/// 预浸料 192 片，两种铺层机抢着用，梁和板都出得来。
#[test]
fn the_composite_hall_turns_tow_into_inspected_parts() {
    let mut works = composite(("", 0));
    works.hall.run(400_000);
    let view = works
        .hall
        .state
        .plant_view(works.hall.at(TERMINAL))
        .unwrap();
    assert!(view.formed && view.cleanliness >= 99, "{view:?}");
    assert!(works.made("composite_beam") >= 8, "{view:?}");
    assert!(works.made("composite_panel") >= 8, "{view:?}");
}

/// 长梁脱模台往南挪两格就掉出了直线：停着并报原因，梁出不来，板照做。
#[test]
fn a_beam_station_out_of_line_stops() {
    let mut works = composite(("comp_trim_beam_t6", 2));
    works.hall.run(400_000);
    let view = works
        .hall
        .state
        .plant_view(works.hall.at(TERMINAL))
        .unwrap();
    assert_eq!(view.stall, Some(Stall::OffLane), "{view:?}");
    assert_eq!(works.made("composite_beam"), 0);
    assert!(works.made("composite_panel") >= 8, "{view:?}");
}
