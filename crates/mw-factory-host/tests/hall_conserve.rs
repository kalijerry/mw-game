//! 厂房货物守恒：往进料口放料，厂房取走，中间反复存盘重开，最后拆终端清点，一件不多一件不少。

mod hall_kit;
#[allow(dead_code)] // 这里只用搭厂房那部分
mod works_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_save::DirStore;
use mw_world::{coord, BlockPos, World, AIR};
use works_kit::{raise, TERMINAL};

/// 只供总装台的外购件：缺减速箱开不了工，所以一件都不会被吃掉。
const ITEMS: [&str; 4] = ["drive_t3", "motor_constant", "coupling_t4", "brake_t4"];
const ROW: [&str; 15] = [
    "plant_control",
    "plant_power",
    "plant_furnace",
    "dl_billet_furnace_t4",
    "dl_forge_press_t4",
    "dl_temper_line_t4",
    "plant_control",
    "plant_power",
    "dl_box_cell_t4",
    "dl_drive_line_t4",
    "plant_control",
    "plant_power",
    "dl_gear_center_t4",
    "dl_run_in_t4",
    "plant_power",
];

/// 南墙上的进料口，从西往东。
fn ports(hall: &Hall) -> Vec<BlockPos> {
    let port = mw_world::BlockRegistry::lookup(&hall.reg, "base:port_item_in").unwrap();
    let mut found = Vec::new();
    for x in 0..64 {
        for z in 0..64 {
            let at = BlockPos::new(coord(x), 2, coord(z));
            if mw_world::BlockAccess::block(&hall.world, at) == Some(port) {
                found.push(at);
            }
        }
    }
    found.sort_by_key(|p| p.x);
    found
}

/// 存盘、从盘上另开一份。`late` 是区块晚到多久：进游戏时区块一块块装进来，游戏时间照走。
fn reload(hall: Hall, turn: u32, late: u64) -> Hall {
    let mut hall = hall;
    let name = format!("mw-hall-conserve-{}-{turn}", std::process::id());
    let dir = std::env::temp_dir().join(name);
    let mut store = DirStore::create(&dir, &hall.reg, Default::default()).unwrap();
    hall.flush();
    assert!(hall.state.save_domains(&mut store).is_empty());
    let mut back = Hall::open(Some(&mut store));
    back.state.align(hall.now, &mut store).unwrap();
    back.now = hall.now;
    back.world = World::new();
    // 终端那块先到，其余晚到：这段时间游戏时间照走。
    let first = hall.at(TERMINAL).chunk();
    for (pos, chunk) in hall.world.shared_chunks() {
        if pos == first {
            back.world.insert_chunk(pos, (*chunk).clone());
        }
    }
    back.flush();
    back.run(late);
    for (pos, chunk) in hall.world.shared_chunks() {
        if pos != first {
            back.world.insert_chunk(pos, (*chunk).clone());
        }
    }
    back.flush();
    std::fs::remove_dir_all(&dir).unwrap();
    back
}

#[test]
fn goods_survive_feeding_and_reloading() {
    let works = raise(
        "plant_terminal_driveline",
        &ROW,
        &ITEMS.map(|k| (k, 0)),
        &[],
        0,
        ("", 0),
    );
    let mut hall = works.hall;
    hall.run(20_000);
    let ins = ports(&hall);
    assert_eq!(ins.len(), ITEMS.len());
    let mut fed = [0u32; 4];
    for turn in 0..40u32 {
        let k = (turn % 4) as usize;
        let (at, item) = (ins[k], hall.item(ITEMS[k]));
        let put = |m: &mut Machine| m.input.insert(item, 7);
        fed[k] += hall.state.industry.with_machine(at, put).unwrap();
        // 长短不一地跑一会儿再存盘，让车停在路上的不同位置。
        hall.run(u64::from(turn % 9) * 250 + 50);
        hall = reload(hall, turn, u64::from(turn % 5) * 500);
        hall.run(u64::from(turn % 3) * 100);
    }
    hall.run(60_000);
    let mut held = [0u32; 4];
    for (k, &at) in ins.iter().enumerate() {
        let item = hall.item(ITEMS[k]);
        let read = |m: &Machine| m.input.count(item);
        held[k] += hall.state.industry.read_machine(at, read).unwrap();
    }
    let terminal = hall.at(TERMINAL);
    hall.world.set_block(terminal, AIR);
    let events = hall.world.drain_events();
    for gone in hall.state.on_events(&hall.world, &events, &mut hall.chests) {
        for (id, n) in gone.items {
            for k in 0..4 {
                if id == hall.item(ITEMS[k]) {
                    held[k] += n;
                }
            }
        }
    }
    assert_eq!(held, fed, "{ITEMS:?}");
}
