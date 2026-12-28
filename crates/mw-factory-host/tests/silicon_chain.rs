//! 半导体厂和封装厂端到端：多晶硅进厂出裸片，裸片和铜板进厂出成品芯片，中间的每一样都留在厂里。

mod clean_hall;
mod hall_kit;

use clean_hall::{build, load, out, TERMINAL};
use hall_kit::Hall;
use mw_machine::{machine_bodies::hulls, Machine};
use mw_world::{BlockPos, BlockRegistry};

/// 4 份多晶硅拉 2 根晶锭（氢 200）；切成 8 片；洗 2 批（水 400）；掺杂 4 批；镀膜 2 批（氧 200）；
/// 写 4 张掩模版；两层各曝光 2 批（每批 4 片、1 张版，水共 1600），中间层间蚀刻 2 批（水 400）；刻蚀 8 批（氢 400），刻蚀机有工艺窗口，没固化工艺卡时每批 8 枚出 7 枚，共 56 枚。
#[test]
fn polysilicon_becomes_chips() {
    let mut hall = Hall::open(None);
    let devices = [
        "crystal_puller_t5+wafer_saw_t5+wafer_cleaner_t5+wafer_cleaner_t5+plant_control+plant_power",
        "wafer_implanter_t5+wafer_implanter_t5+film_coater_t5+film_coater_t5+plant_control+plant_power",
        "mask_writer_t5+wafer_stepper_t5+wafer_etcher_t5+wafer_etcher_t5+plant_control+plant_power",
        "layer_etcher_t5+plant_control+plant_power",
    ];
    let fluids = [
        ("hydrogen", 600),
        ("distilled_water", 1200),
        // 单罐装不下两层曝光的水，分两个口进。
        ("distilled_water", 1200),
        ("oxygen", 200),
    ];
    let names = fluids.map(|f| f.0);
    let out = out(build(&mut hall, "plant_terminal_wafer", &names, &devices));
    // 先等净化到顶再投料，良率才是满的。
    hall.run(120_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!((view.devices, view.cleanliness), (13, 100), "{view:?}");
    let goods = [
        ("polysilicon", 4),
        ("quartz_crucible", 2),
        ("mask_blank", 4),
    ];
    load(&mut hall, &goods, &fluids);
    hall.run(360_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(hall.output(out, "chip_g2"), 56, "{view:?}");
    for kept in [
        "boule_silicon",
        "wafer_blank",
        "wafer_clean",
        "wafer_doped",
        "wafer_filmed",
        "photomask",
        "wafer_l1",
        "wafer_l1_ready",
        "wafer_g2",
    ] {
        assert_eq!(hall.output(out, kept), 0, "{kept}");
    }
}

/// 2 张铜板冲 16 个引线框：二代 8 枚、三代 4 枚、四代 4 枚成品各用一个。
/// 焊锡 2×20 + 40 + 80 = 160 毫升；塑封 1 批用沙 1、石脑油 100。
#[test]
fn chips_become_packaged_parts() {
    let mut hall = Hall::open(None);
    let devices = [
        "frame_stamper_t5+die_bonder_t5+wire_bonder_t5+mold_press_t5+plant_control+plant_power",
        "trim_tester_t5+flip_bonder_t6+stack_bonder_t7+plant_control+plant_power",
    ];
    let fluids = [("molten_tin", 160), ("naphtha", 100)];
    let names = fluids.map(|f| f.0);
    let out = out(build(&mut hall, "plant_terminal_pack", &names, &devices));
    hall.run(120_000);
    let goods = [
        ("copper_plate", 2),
        ("chip_g2", 8),
        ("chip_g3", 4),
        ("chip_g4", 8),
        ("wire", 2),
        ("sand", 1),
    ];
    load(&mut hall, &goods, &fluids);
    hall.run(120_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    let made = ["ic_g2", "ic_g3", "ic_g4", "lead_frame", "ic_molded"].map(|k| hall.output(out, k));
    assert_eq!(made, [8, 4, 4, 0, 0], "{view:?}");
}

/// 清洗 4 片用 200 毫升纯水，出 200 毫升废水。没装出液口就直接排掉，不耽误清洗；装了就接得到。
#[test]
fn cleaning_water_drains_away_or_is_collected() {
    for collect in [false, true] {
        let mut hall = Hall::open(None);
        let devices = ["wafer_cleaner_t5+plant_control+plant_power"];
        let fluids = [("distilled_water", 400)];
        let far = build(
            &mut hall,
            "plant_terminal_wafer",
            &["distilled_water"],
            &devices,
        );
        let sewer = BlockPos::new(far.x, 2, 4);
        if collect {
            hall.put(sewer, "port_fluid_out_t1");
            hall.flush();
        }
        load(&mut hall, &[("wafer_blank", 8)], &fluids);
        hall.run(150_000);
        assert_eq!(hall.output(out(far), "wafer_clean"), 8, "{collect}");
        if collect {
            let waste = hall.state.industry.shop.fluid_id("waste_water").unwrap();
            let read = |m: &mut Machine| m.tanks_out[0].read().unwrap().contents();
            let got = hall.state.industry.with_machine(sewer, read);
            assert_eq!(got, Some(Some((waste, 400))));
        }
    }
}

/// 满洁净时五档量具每批分出一件，六档量具八件全收。
#[test]
fn feed_inspection_conserves_the_batch() {
    for (device, good) in [("line_casing_t5", 7), ("line_casing_t6", 8)] {
        let mut hall = Hall::open(None);
        let devices = [
            "plant_control+plant_power",
            "frame_stamper_t5+die_bonder_t5+wire_bonder_t5+mold_press_t5+plant_control+plant_power",
        ];
        let port = out(build(&mut hall, "plant_terminal_pack", &[], &devices));
        hall.put(BlockPos::new(4, 2, 4), device);
        hall.flush();
        hall.run(120_000);
        load(&mut hall, &[("bench_pending", 8)], &[]);
        hall.run(120_000);
        assert_eq!(hall.output(port, "bench_pass"), good);
        assert_eq!(hall.output(port, "bench_reject"), 8 - good);
    }
}

/// 钢厂和封装厂也参与推导，不把钢、成品芯片或检测合格件当原料。
#[test]
fn tungsten_and_assembly_close_their_loops() {
    use mw_content::survival::{reachable_from, RAW};
    use std::collections::BTreeSet;

    let (items, recipes) = mw_content::plant_items_with(r#"{"items": []}"#).unwrap();
    let mut raw: BTreeSet<_> = RAW.split_whitespace().collect();
    let have = loop {
        let seeds = raw.iter().copied();
        let have = reachable_from(&items, &recipes, seeds, |_| true).unwrap();
        let before = raw.len();
        for step in mw_factory_host::plant_steps() {
            if have.contains(step.block) && step.inputs.iter().all(|(k, _)| have.contains(*k)) {
                let made = step.outputs.iter().map(|(k, _)| *k);
                raw.extend(made.filter(|k| items.id(k).is_some()));
            }
        }
        if before == raw.len() {
            break have;
        }
    };
    let goals = [
        "w_filament",
        "w_reclaim",
        "bench_pending",
        "bench_reseal",
        "bench_pass",
        "bench_rack",
    ];
    let missing: Vec<_> = goals.into_iter().filter(|k| !have.contains(*k)).collect();
    assert!(missing.is_empty(), "生存里做不出：{missing:?}");
}

/// 在终端上把刻蚀机调到窗口中心、试产一批、固化成卡：试产吃掉一片，其余每片出满 8 枚。
/// 同样 8 片，试产吃掉 1 片，剩下 7 片每片出满 8 枚，共 56 枚（不固化时 7 片只出 49 枚）。
#[test]
fn a_fixed_card_brings_the_etchers_back_to_full_yield() {
    assert_eq!(chips_with_a_fixed_card(false), 56);
}

/// 数据线少铺一台：只有接着的那台按卡出 8 枚，漏接的仍出 7 枚，总数落在两头之间。
#[test]
fn an_etcher_without_a_data_line_runs_without_the_card() {
    let chips = chips_with_a_fixed_card(true);
    assert!(chips > 49 && chips < 56, "{chips}");
}

/// 工艺库放在刻蚀机顶上，数据线沿顶面铺过去；`skip` 时最后一台顶上不铺。
fn wire_up(hall: &mut Hall, skip: bool) {
    let etcher = hall.reg.lookup("base:wafer_etcher_t5").unwrap();
    let is_etcher = |hall: &Hall, p: BlockPos| {
        let here = mw_world::BlockAccess::block(&hall.world, p);
        here.is_some_and(|b| hall.reg.state(b).map(|s| s.first) == Some(etcher))
    };
    let mut cells = Vec::new();
    for (x, y, z) in (1..80).flat_map(|x| (1..8).flat_map(move |y| (1..40).map(move |z| (x, y, z))))
    {
        let p = BlockPos::new(x, y, z);
        if is_etcher(hall, p) {
            cells.push(p);
        }
    }
    assert_eq!(cells.len(), 2);
    cells.sort_by_key(|p| p.x);
    let hull = hulls()
        .iter()
        .find(|h| h.block == "wafer_etcher_t5")
        .unwrap();
    let [wide, high, _] = hull.size.map(mw_world::coord);
    let (top, z) = (cells[0].y + high, cells[0].z);
    // 从第一台的西沿铺到最后一台的东沿；漏接时只铺到第一台顶上。
    let west = cells[0].x - mw_world::coord(hull.home()[0]);
    let last = cells[usize::from(!skip)].x - mw_world::coord(hull.home()[0]);
    let end = last + wide - 1;
    hall.put(BlockPos::new(west, top, z), "process_library");
    for x in west + 1..=end {
        hall.put(BlockPos::new(x, top, z), "data_line");
    }
    hall.flush();
}

fn chips_with_a_fixed_card(skip: bool) -> u32 {
    let mut hall = Hall::open(None);
    let devices = [
        "crystal_puller_t5+wafer_saw_t5+wafer_cleaner_t5+wafer_cleaner_t5+plant_control+plant_power",
        "wafer_implanter_t5+wafer_implanter_t5+film_coater_t5+film_coater_t5+plant_control+plant_power",
        "mask_writer_t5+wafer_stepper_t5+wafer_etcher_t5+wafer_etcher_t5+plant_control+plant_power",
        "layer_etcher_t5+plant_control+plant_power",
    ];
    let fluids = [
        ("hydrogen", 600),
        ("distilled_water", 1200),
        // 单罐装不下两层曝光的水，分两个口进。
        ("distilled_water", 1200),
        ("oxygen", 200),
    ];
    let names = fluids.map(|f| f.0);
    let out = out(build(&mut hall, "plant_terminal_wafer", &names, &devices));
    wire_up(&mut hall, skip);
    hall.run(120_000);
    let window = mw_process_window::Window::of("wafer_etcher_t5#2");
    let start = hall.state.process_bench(TERMINAL).unwrap().settings;
    for (axis, name) in ["temp", "takt", "feed"].iter().enumerate() {
        let (now, want) = (start.0[axis], window.0[axis]);
        let dir = if now < want { "up" } else { "down" };
        for _ in 0..now.abs_diff(want) {
            let key = format!("proc_{name}_{dir}");
            hall.state.press_site(TERMINAL, &key).unwrap();
        }
    }
    hall.state.press_site(TERMINAL, "proc_trial").unwrap();
    let goods = [
        ("polysilicon", 4),
        ("quartz_crucible", 2),
        ("mask_blank", 4),
    ];
    load(&mut hall, &goods, &fluids);
    let mut waited = 0;
    while hall.state.process_bench(TERMINAL).unwrap().waiting {
        hall.run(1_000);
        waited += 1;
        assert!(waited < 240, "料一直没到试产台");
    }
    let bench = hall.state.process_bench(TERMINAL).unwrap();
    assert_eq!(bench.trial.map(|t| t.score), Some(100), "{bench:?}");
    hall.state
        .press_site(TERMINAL, "proc_fix_material")
        .unwrap();
    hall.run(360_000);
    hall.output(out, "chip_g2")
}

#[test]
fn etch_fines_go_back_to_the_puller() {
    let mut hall = Hall::open(None);
    let devices = ["crystal_puller_t5+wafer_etcher_t5+plant_control+plant_power"];
    let fluids = ["hydrogen", "hydrogen"];
    let out = out(build(&mut hall, "plant_terminal_wafer", &fluids, &devices));
    hall.run(120_000);
    let goods = [
        ("fines_silicon", 24),
        ("quartz_crucible", 1),
        ("wafer_g2", 8),
    ];
    load(&mut hall, &goods, &[("hydrogen", 600), ("hydrogen", 600)]);
    hall.run(300_000);
    // 投 24 份加刻蚀废下的 8 份凑满一炉；出料口只见裸片和晶锭。
    assert_eq!(hall.output(out, "fines_silicon"), 0);
    assert_eq!(hall.output(out, "boule_silicon"), 1);
    assert_eq!(hall.output(out, "chip_g2"), 56);
}
