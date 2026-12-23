#![cfg(feature = "factory")]
mod kit;
use kit::cfg;
use mw_play::VoxelGame;
use mw_player::CellVec;
use mw_player::{FrameInput, Hit};
use mw_world::{BlockPos, BlockRegistry, Coord};

fn run(g: &mut VoxelGame, frames: usize) {
    for _ in 0..frames {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn hit_at(p: BlockPos) -> Option<Hit> {
    Some(Hit {
        cell: CellVec::new(p.x, p.y, p.z),
        normal: CellVec::Y,
        distance: 2.0,
    })
}

fn spot(g: &mut VoxelGame) -> BlockPos {
    run(g, 300);
    let f = g.player().body.pos;
    BlockPos::new(
        f.x.floor() as Coord + 2,
        f.y.floor() as Coord + 3,
        f.z.floor() as Coord,
    )
}

#[test]
fn looking_at_a_machine_shows_name_id_source_and_status() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    let at = spot(&mut g);
    assert!(g.look_info(None, false).is_none());
    let press = g.registry().lookup("base:press").unwrap();
    g.set_block(at, press);
    run(&mut g, 5);
    let info = g.look_info(hit_at(at), false).expect("机器有信息");
    assert_eq!(info.lines[0], "冲压机");
    assert_eq!(info.lines[1], "base:press · 来源 base");
    assert!(info.lines[2].starts_with("空闲"), "{:?}", info.lines);
    assert_eq!(info.lines.len(), 3, "不展开只有标题、id 和状态");
    let more = g.look_info(hit_at(at), true).unwrap();
    assert!(more
        .lines
        .iter()
        .any(|l| l.starts_with("挖掘") || l == "瞬间破坏"));
    assert!(more.lines.iter().any(|l| l.starts_with("状态：")));
    assert!(more.lines.iter().any(|l| l.starts_with("累计耗能")));
}

#[test]
fn a_machine_lists_its_slots_and_a_tank_names_its_fluid() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    let at = spot(&mut g);
    g.set_block(at, g.registry().lookup("base:press").unwrap());
    run(&mut g, 5);
    let ingot = g.items().id("iron_ingot").unwrap();
    g.industry()
        .unwrap()
        .with_machine(at, |mach| mach.input.insert(ingot.0, 3));
    let more = g.look_info(hit_at(at), true).unwrap();
    assert!(
        more.lines.iter().any(|l| l == "输入槽：铁锭 × 3"),
        "{:?}",
        more.lines
    );
    let icon = g.look_info(hit_at(at), false).unwrap().icon;
    assert!(icon.is_some(), "机器有物品图标");

    let tank_at = BlockPos::new(at.x, at.y, at.z + 3);
    g.set_block(tank_at, g.registry().lookup("base:tank").unwrap());
    run(&mut g, 5);
    let water = g
        .industry()
        .unwrap()
        .fluid_key(1)
        .map(str::to_string)
        .unwrap();
    assert_eq!(water, "water");
    g.tank_at(tank_at)
        .unwrap()
        .write()
        .unwrap()
        .fill(1, 500)
        .unwrap();
    let info = g.look_info(hit_at(tank_at), false).unwrap();
    assert!(
        info.lines
            .iter()
            .any(|l| l.starts_with("水（base:water） 500 /")),
        "{:?}",
        info.lines
    );
}

#[test]
fn look_info_is_read_only_and_keeps_machine_revision() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    let at = spot(&mut g);
    g.set_block(at, g.registry().lookup("base:press").unwrap());
    run(&mut g, 5);
    let before = g
        .production_revision(mw_mod_machine::MACHINE_ID)
        .expect("机器模块修订号");
    let info = g.look_info(hit_at(at), true).expect("机器信息");
    assert_eq!(info.lines[0], "冲压机");
    assert_eq!(
        g.production_revision(mw_mod_machine::MACHINE_ID),
        Some(before),
        "只读准星查询不应增加机器模块修订号"
    );
}
