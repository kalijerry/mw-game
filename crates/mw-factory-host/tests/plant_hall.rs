//! 晶圆厂房端到端（单机与服务端共用 `FactoryState`）：围合成形、净化到开工线、
//! 晶锭、镀膜片与流体从进料口进，曝光片留在厂内接着刻成裸片，原片和裸片从出料口出，存档读回后厂房仍在。

mod hall_kit;

use hall_kit::Hall;
use mw_save::DirStore;
use mw_world::{delta3, BlockPos, Coord, AIR, HORIZONTAL_LIMIT};

const TERMINAL: BlockPos = BlockPos::new(24, 2, 10);
const IN: BlockPos = BlockPos::new(1, 2, 3);
const WATER: BlockPos = BlockPos::new(1, 2, 5);
const GAS: BlockPos = BlockPos::new(1, 2, 6);
const OUT: BlockPos = BlockPos::new(25, 2, 3);
const ENERGY: BlockPos = BlockPos::new(25, 2, 5);
const CABLE: BlockPos = BlockPos::new(26, 2, 5);
const SOURCE: BlockPos = BlockPos::new(27, 2, 5);

/// 各种外壳混着用也算同一间厂房。
const WALLS: [&str; 6] = [
    "cleanroom_panel",
    "plant_wall",
    "plant_roof",
    "plant_window_band",
    "plant_column",
    "plant_truss",
];

/// 内部 x 2..=24、y 2..=7、z 2..=11，共 1380 格；三个工位中间夹着控制柜和配电柜，连成一组，正面朝北。
fn build(hall: &mut Hall) {
    hall.shell(BlockPos::new(25, 8, 12), &WALLS);
    for x in [4, 8, 12, 16, 18, 20, 22, 24] {
        hall.put(BlockPos::new(x, 8, 4), "plant_filter_t3");
    }
    hall.put(IN, "port_item_in");
    hall.put(WATER, "port_fluid_in_t1");
    hall.put(BlockPos::new(6, 8, 4), "plant_exhaust");
    hall.put(GAS, "port_fluid_in_t1");
    hall.put(OUT, "port_item_out");
    hall.put(ENERGY, "port_energy_t5");
    hall.put(CABLE, "cable_t5");
    hall.put(SOURCE, "creative_source");
    hall.put(TERMINAL, "plant_terminal_wafer");
    // 占 x 4–7、8–9、10–13、14–16、17–21。
    hall.put(BlockPos::new(6, 2, 3), "wafer_etcher_t5");
    hall.put(BlockPos::new(9, 2, 3), "plant_control");
    hall.put(BlockPos::new(12, 2, 3), "wafer_saw_t5");
    hall.put(BlockPos::new(15, 2, 3), "plant_power");
    hall.put(BlockPos::new(19, 2, 3), "wafer_stepper_t5");
    hall.flush();
}

#[test]
fn hall_purifies_then_makes_chips_and_survives_reload() {
    let mut hall = Hall::open(None);
    build(&mut hall);
    // 成形检测按游戏时间推进，过一刻后出入口才开容量。
    hall.run(100);
    let rod = hall.item("boule_silicon");
    // 第二层的料：这间小厂只摆了一台光刻机，没有层间蚀刻机。
    let wafer = hall.item("wafer_l1_ready");
    let mask = hall.item("photomask");
    let put = |m: &mut mw_machine::Machine| {
        m.input.insert(rod, 2) + m.input.insert(wafer, 4) + m.input.insert(mask, 1)
    };
    assert_eq!(hall.state.industry.with_machine(IN, put), Some(7));
    for (at, key, ml) in [(WATER, "distilled_water", 400), (GAS, "hydrogen", 200)] {
        let fluid = hall.state.industry.shop.fluid_id(key).unwrap();
        let fill = |m: &mut mw_machine::Machine| m.tanks_in[0].write().unwrap().fill(fluid, ml);
        assert_eq!(hall.state.industry.with_machine(at, fill), Some(Ok(ml)));
    }

    hall.run(1_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert!(view.formed && view.missing.is_empty(), "{view:?}");
    assert_eq!((view.devices, view.required), (3, 90));
    assert_eq!(hall.state.plant_at(BlockPos::new(19, 2, 3)), Some(TERMINAL));
    assert_eq!(hall.state.plant_at(CABLE), None);

    // 进料口在厂房的第 8 刻发车，前面已走过 2 刻，所以是 0.3 秒时，到现在走了 14 刻、0.7 秒。
    // 口贴着地面，由地面机器人沿过道送。从口前 (2,3) 出发绕开排头的刻蚀机，停在设备旁边：
    // 晶锭去切片机走 11 步，加装卸两格共 13 格、3.25 秒，走到 700/3250；
    // 镀膜片和掩模版各一车去光刻机，都走 18 步，共 20 格、5 秒，走到 700/5000。
    let carts = hall.state.cart_marks([13, 3, 4], 32);
    let seen: Vec<_> = carts
        .iter()
        .map(|c| (c.from, c.to, c.count, c.permille))
        .collect();
    let from = [1, 2, 3];
    let want = [
        (from, [12, 2, 3], 2, 215),
        (from, [19, 2, 3], 1, 140),
        (from, [19, 2, 3], 4, 140),
    ];
    assert_eq!(seen, want, "{carts:?}");
    let steps = |c: &mw_factory_host::CartMark| -> i32 {
        let far = |a, b| delta3(a, b).map(i32::abs).iter().sum::<i32>();
        c.route.windows(2).map(|w| far(w[0], w[1])).sum()
    };
    assert_eq!(carts.iter().map(steps).collect::<Vec<_>>(), [11, 18, 18]);
    assert!(hall.state.cart_marks([200, 3, 4], 16).is_empty());

    // 风量 4000、1380 格：每秒 2.9 点，约 35 秒到 100。
    // 一批曝光 32 秒，后面四批刻蚀一台排队做。
    hall.run(140_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(view.cleanliness, 100, "{view:?}");
    // 两根晶锭各切四片，厂里没有清洗台，直接出厂；四片镀膜片耗一张版曝光后留在厂内，刻成各 6 到 8 枚裸片。
    assert_eq!(hall.output(OUT, "wafer_blank"), 8, "{view:?}");
    let chips = hall.output(OUT, "chip_g2");
    assert!((24..=32).contains(&chips), "{chips} {view:?}");
    assert_eq!(hall.output(OUT, "wafer_g2"), 0, "{view:?}");
    // 料都用完了，页面要说清缺哪样：四批刻蚀正好用光氢气，按设备顺序先报它。
    let short = hall.state.plant_short(&view);
    assert_eq!(short[0], ("hydrogen".to_owned(), true), "{view:?}");

    let view = reopened(hall, "near");
    assert!(view.formed && !view.checking, "{view:?}");
}

/// 存盘后另开一份读回来，返回读回后的厂房状态。
fn reopened(mut hall: Hall, tag: &str) -> mw_factory_host::HallView {
    let dir = std::env::temp_dir().join(format!("mw-plant-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = DirStore::create(&dir, &hall.reg, Default::default()).unwrap();
    assert!(hall.state.save_domains(&mut store).is_empty());
    let mut back = Hall::open_at(hall.base, Some(&mut store));
    back.state.align(hall.now, &mut store).unwrap();
    back.world = hall.world;
    let pos = back.at(TERMINAL);
    let new = back.world.block_or_air(pos);
    let placed = mw_world::WorldEvent::BlockChanged { pos, old: AIR, new };
    back.state
        .on_events(&back.world, &[placed], &mut back.chests);
    let _ = std::fs::remove_dir_all(&dir);
    back.state.plant_view(pos).unwrap()
}

/// 在 `base` 处开工一秒，返回相对 `base` 的小车路线和进度。
fn first_second(base: BlockPos) -> Vec<(Vec<[i32; 3]>, u32, [f64; 3])> {
    let mut hall = Hall::open_at(base, None);
    build(&mut hall);
    hall.run(100);
    let input = hall.at(IN);
    let [rod, wafer] = ["boule_silicon", "wafer_filmed"].map(|k| hall.item(k));
    let put = |m: &mut mw_machine::Machine| m.input.insert(rod, 2) + m.input.insert(wafer, 2);
    assert_eq!(hall.state.industry.with_machine(input, put), Some(4));
    hall.run(1_000);
    let corner = [base.x, base.y, base.z];
    let near = hall.at(BlockPos::new(13, 3, 4));
    let carts = hall.state.cart_marks([near.x, near.y, near.z], 32);
    let seen = carts.iter().map(|c| {
        let route = c.route.iter().map(|&p| delta3(p, corner)).collect();
        let at = c.position();
        let local = [0, 1, 2].map(|i| at[i] - corner[i] as f64);
        (route, c.permille, local)
    });
    let seen = seen.collect();
    hall.run(80_000);
    assert_eq!(hall.output(OUT, "wafer_blank"), 8, "{base:?}");
    let view = reopened(hall, &format!("{}", base.x));
    assert!(view.formed && !view.checking, "{view:?}");
    seen
}

/// 世界边缘的厂房同原点附近的一样成形、送料、出货、存读档。
#[test]
fn a_hall_at_the_edge_of_the_world_works_like_one_at_the_origin() {
    let near = first_second(BlockPos::new(0, 0, 0));
    assert_eq!(near.len(), 2);
    // 各口按位置错开发车；取 160 的倍数，既对齐区块，发车的刻也和原点一样。
    let edge = Coord::try_from(HORIZONTAL_LIMIT).unwrap() / 160 * 160 - 320;
    for x in [edge, -edge] {
        let far = first_second(BlockPos::new(x, 0, -x));
        for (a, b) in near.iter().zip(&far) {
            assert_eq!((&a.0, a.1), (&b.0, b.1), "{x}");
            // 双精度在千亿格处仍精确到约 0.00002 格。
            assert!(
                (0..3).all(|i| (a.2[i] - b.2[i]).abs() < 1e-3),
                "{a:?} {b:?}"
            );
        }
        assert_eq!(near.len(), far.len());
    }
}
