//! 厂房图纸：名字都查得到，四个朝向按图补齐后都真成形，玩家自己改过的墙不会被拆。

mod hall_kit;

use hall_kit::Hall;
use mw_factory_host::{hall_prints_of, HallPlan, HallPrint, HALL_PRINTS};
use mw_mod_plant::Stall;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Chunk, ChunkPos, AIR};

const TERMINAL: BlockPos = BlockPos::new(0, 80, 0);

fn site(print: &HallPrint) -> Hall {
    let mut hall = Hall::open(None);
    let far = print.last.into_iter().max().unwrap() / 16 + 1;
    for x in -far..=far {
        for z in -far..=far {
            for y in 4..9 {
                hall.world
                    .insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(AIR));
            }
        }
    }
    hall.world.drain_events();
    hall.put(TERMINAL, print.terminal_block);
    hall
}

fn plan(hall: &Hall, print: &HallPrint, turn: u8) -> HallPlan {
    let look = |p| hall.world.block(p);
    let plan = print.plan(&hall.reg, TERMINAL, turn, look);
    plan.unwrap_or_else(|| panic!("{} 有查不到的方块", print.id))
}

/// 按图补齐，再推进到检测完。
fn raise(hall: &mut Hall, print: &HallPrint, turn: u8) {
    for (at, block) in plan(hall, print, turn).gaps().collect::<Vec<_>>() {
        hall.world.set_block_with(at, block, &hall.reg);
    }
    hall.run(3_000);
}

#[test]
fn every_print_forms_whichever_way_it_faces() {
    for print in HALL_PRINTS {
        for turn in 0..4 {
            let mut hall = site(print);
            raise(&mut hall, print, turn);
            let view = hall.state.plant_view(TERMINAL).unwrap();
            assert!(view.formed, "{} 转 {turn}：{view:?}", print.id);
            assert_eq!(view.missing, [], "{} 转 {turn}", print.id);
            let machines = print
                .fixtures
                .iter()
                .filter(|(at, _)| (0..3).all(|i| at[i] > 0 && at[i] < print.last[i]));
            // 压板线几件连成一台，按件数和按台数对不上，只要求至少有设备。
            assert!(view.devices > 0 && view.devices <= machines.count() as u64);
            assert_ne!(view.stall, Some(Stall::NoDevices));
            assert_eq!(plan(&hall, print, turn).gaps().count(), 0, "{}", print.id);
        }
    }
}

#[test]
fn walls_the_player_changed_are_left_alone() {
    let print = hall_prints_of("base:plant_terminal_wafer")
        .next()
        .unwrap()
        .1;
    let mut hall = site(print);
    raise(&mut hall, print, 0);
    // 普通墙换成玻璃、管道都算数；过滤单元换成墙要补回来。
    let at = |c: [i32; 3]| TERMINAL.offset([0, 1, 2].map(|i| c[i] - print.terminal[i]));
    hall.put(at([20, 7, 0]), "glass");
    hall.put(at([21, 7, 0]), "pipe_t0");
    assert_eq!(plan(&hall, print, 0).gaps().count(), 0);
    let layout = print.layout();
    let filter = layout.iter().find(|(_, n)| n.starts_with("plant_filter"));
    let (&cell, name) = filter.unwrap();
    hall.put(at(cell), "plant_wall");
    let want = hall.reg.lookup(&format!("base:{name}")).unwrap();
    let gaps: Vec<_> = plan(&hall, print, 0).gaps().collect();
    assert_eq!(gaps, [(at(cell), want)]);
}

#[test]
fn ground_in_the_way_of_a_machine_is_counted() {
    let print = hall_prints_of("base:plant_terminal_steel")
        .next()
        .unwrap()
        .1;
    let mut hall = site(print);
    assert_eq!(plan(&hall, print, 0).blocked, 0);
    // 压在焦炉主格上方的一块石墙。
    let oven = print.fixtures[0].0;
    let at = [0, 1, 2].map(|i| oven[i] - print.terminal[i]);
    hall.put(TERMINAL.offset([at[0], at[1] + 1, at[2]]), "concrete");
    assert_eq!(plan(&hall, print, 0).blocked, 1);
}
