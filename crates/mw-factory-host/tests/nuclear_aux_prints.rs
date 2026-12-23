//! 核电站辅助模块图纸（冷却塔、循环水泵房、开关站）：
//! - 均挂在 `plant_terminal_reactor` 下，四个朝向都能无缺格铺完；
//! - 冷却塔铺在汽轮机组旁时，收腰汽口直接接入 `PowerPlantSite` 的白汽反馈；
//! - 泵房流体接口与开关站电缆母线在铺完后直接就位连通。

mod grand_kit;

use grand_kit::{at, Site, GRAND, INLETS, OUTLETS};
use mw_factory_host::{hall_prints_of, HallPrint};
use mw_world::spectacle::SpectacleKind;
use mw_world::{BlockAccess, BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, AIR};

const TERMINAL: BlockPos = BlockPos::new(10, 0, -10);
const AUX_IDS: [&str; 3] = ["cooling_tower", "pump_house", "switchyard"];

fn roomy() -> Site {
    let mut s = Site::open();
    // 补上图纸用到但 `grand_kit` 没登记的装饰/围栏/灯具块。
    for name in [
        "base:cooling_tower",
        "base:insulator",
        "base:floor_grate",
        "base:fence_steel",
        "base:vault_slate_brick",
        "base:vault_panel_lit_bright",
        "base:door_steel",
        "base:door_shutter",
        "base:copper_block",
        "base:line_casing_t1",
        "base:line_casing_t3",
        "base:fluid_pipe_t3",
        "base:cable_t5",
        "base:port_fluid_in_t3",
        "base:port_fluid_out_t3",
        "base:port_energy_t3",
        "base:port_energy_t6",
        "base:shell_t3",
    ] {
        if s.reg.lookup(name).is_none() {
            s.reg.register(BlockDef::solid(name, 0)).unwrap();
        }
    }
    for cx in -4..=4 {
        for cz in -4..=4 {
            for cy in -1..=2 {
                let pos = ChunkPos::new(cx, cy, cz);
                if s.world.chunk(pos).is_none() {
                    s.world.insert_chunk(pos, Chunk::filled(AIR));
                }
            }
        }
    }
    s.world.drain_events();
    s
}

fn find_print(id: &str) -> &'static HallPrint {
    hall_prints_of("base:plant_terminal_reactor")
        .map(|(_, p)| p)
        .find(|p| p.id == id)
        .unwrap_or_else(|| panic!("反应堆终端缺少图纸 {id}"))
}

fn raise(s: &mut Site, print: &HallPrint, terminal: BlockPos, turn: u8) -> usize {
    let plan = print
        .plan(&s.reg, terminal, turn, |p| s.world.block(p))
        .unwrap_or_else(|| panic!("{} 存在未知方块", print.id));
    assert_eq!(plan.blocked, 0, "{} 转 {turn} 被挡住", print.id);
    let gaps: Vec<_> = plan.gaps().collect();
    let count = gaps.len();
    for (pos, block) in gaps {
        s.world.set_block(pos, block);
    }
    s.flush();
    count
}

#[test]
fn all_three_nuclear_aux_prints_lay_out_in_every_facing() {
    let got: Vec<_> = hall_prints_of("base:plant_terminal_reactor")
        .map(|(_, p)| p.id)
        .collect();
    assert_eq!(got, AUX_IDS);
    for id in AUX_IDS {
        let print = find_print(id);
        for turn in 0..4 {
            let mut s = roomy();
            s.put(TERMINAL, print.terminal_block);
            let placed = raise(&mut s, print, TERMINAL, turn);
            assert!(placed > 200, "{id} 转 {turn} 只放了 {placed} 格");
            let after = print
                .plan(&s.reg, TERMINAL, turn, |p| s.world.block(p))
                .unwrap();
            assert_eq!(after.gaps().count(), 0, "{id} 转 {turn} 仍有缺口");
        }
    }
}

#[test]
fn raised_cooling_tower_steams_from_a_running_grand_turbine() {
    let mut s = roomy();
    s.grand(&INLETS, &OUTLETS);
    s.wake(1);
    let tower = find_print("cooling_tower");
    s.put(TERMINAL, tower.terminal_block);
    raise(&mut s, tower, TERMINAL, 0);

    let plumes = |s: &Site| {
        s.state
            .spectacles(&s.world)
            .into_iter()
            .filter(|(_, x)| x.kind == SpectacleKind::Plume)
            .map(|(_, x)| x)
            .collect::<Vec<_>>()
    };
    let idle = plumes(&s);
    assert_eq!(idle.len(), 1, "整座冷却塔应只算一个汽口：{idle:?}");
    assert_eq!(idle[0].permille, 0);

    for d in INLETS {
        s.fill(d, "steam", 8_000);
    }
    s.run(100, 1_000);
    let active = plumes(&s);
    assert_eq!(active.len(), 1);
    assert!(active[0].permille > 0, "机组运转时冷却塔应冒白汽");
    assert_ne!(active[0].at, at([0, 0, 0]));
    assert!(s.state.structures.formed(GRAND));
}
