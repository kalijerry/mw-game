//! 准星看机器：名字、id、状态、输入槽和储罐液体都来自服务端，看一眼不改机器。
use super::machine_kit::{contents, order, place, CONFIGURE, INSERT};
use crate::kit::run_ms;
use crate::world;
use mw_net_glue::Stepper;
use mw_play::LookInfo;
use mw_player::{CellVec, Hit};
use mw_world::BlockPos;

/// 和桌面端一样：看一眼记下要问的格子，问服务端，装回来再画卡片。
fn look(b: &mut Stepper, at: BlockPos, expand: bool) -> LookInfo {
    let hit = Some(Hit {
        cell: CellVec::new(at.x, at.y, at.z),
        normal: CellVec::Y,
        distance: 2.0,
    });
    b.game.look_info(hit, expand).expect("机器有信息");
    assert_eq!(b.game.take_looked_machine(), Some(at));
    let data = b.machine(at).unwrap();
    b.game.install_looked_machine(at, data.as_deref());
    b.game.look_info(hit, expand).expect("机器信息")
}

#[test]
fn looking_at_a_machine_shows_name_id_source_and_status() {
    let mut w = world(7);
    let b = &mut w.bench;
    assert!(b.game.look_info(None, false).is_none());
    let at = place(b, [1, 0, -1], "base:press");
    let info = look(b, at, false);
    assert_eq!(info.lines[0], "冲压机");
    assert_eq!(info.lines[1], "base:press · 来源 base");
    assert!(info.lines[2].starts_with("空闲"), "{:?}", info.lines);
    assert_eq!(info.lines.len(), 3, "不展开只有标题、id 和状态");
    assert!(info.icon.is_some(), "机器有物品图标");
    let more = look(b, at, true);
    assert!(more
        .lines
        .iter()
        .any(|l| l.starts_with("挖掘") || l == "瞬间破坏"));
    assert!(more.lines.iter().any(|l| l.starts_with("状态：")));
    assert!(more.lines.iter().any(|l| l.starts_with("累计耗能")));
}

#[test]
fn a_machine_lists_its_slots_and_looking_changes_nothing() {
    let mut w = world(7);
    let b = &mut w.bench;
    let at = place(b, [1, 0, -1], "base:press");
    b.hold("iron_ingot", 3).unwrap();
    order(b, at, INSERT, "iron_ingot", 3);
    // 窗口编码里带着服务端的工厂域修订。
    let before = contents(b, at);
    let more = look(b, at, true);
    assert!(
        more.lines.iter().any(|l| l == "输入槽：铁锭 × 3"),
        "{:?}",
        more.lines
    );
    assert_eq!(contents(b, at), before, "只读准星查询不应改动机器");
}

#[test]
fn a_tank_names_its_fluid() {
    let mut w = world(7);
    let b = &mut w.bench;
    let cell = |k: i32| [2 + k, 2, 2];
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
        order(b, b.at(p[0], p[1], p[2]), CONFIGURE, "arrow:0", 1);
    }
    run_ms(b, 10_000);
    let [x, y, z] = cell(2);
    let tank = b.at(x, y, z);
    let info = look(b, tank, false);
    assert!(
        info.lines
            .iter()
            .any(|l| l.starts_with("水（base:water） ") && l.contains(" / ")),
        "{:?}",
        info.lines
    );
}
