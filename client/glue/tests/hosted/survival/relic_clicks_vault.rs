//! 右键封存宝箱和档案柜（#3761）。
use super::relic_clicks_site::{ruin_world, visit};
use crate::right_click;
use mw_net_glue::{Stepper, Window};
use mw_ui::slot_ops::{SlotOp, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::BlockPos;
/// 服务端记着的箱内物品，按（名字，数量）排序。
fn contents(b: &mut Stepper, at: BlockPos) -> Vec<(String, u32)> {
    b.sync(at).unwrap();
    let data = b.chest(at).unwrap().expect("那里应是容器");
    b.game.install_remote_chest(at, &data).unwrap();
    let chest = b.game.chest_at(at).expect("那里应是箱子");
    let chest = chest.read().unwrap();
    let stacks = chest.slots().iter().flatten();
    let mut all: Vec<_> = stacks
        .map(|s| (b.items.get(s.item).key.clone(), s.count))
        .collect();
    all.sort();
    all
}

#[test]
fn a_sealed_chest_is_filled_by_the_first_click_only() {
    let mut w = ruin_world();
    let b = &mut w.bench;
    let at = visit(b, [-31, 43, -458], "base:ruin_sealed_chest");
    right_click(b, at);
    assert_eq!(b.game.block(at), Some(b.block_id("base:chest")));
    let loot = [
        ("iron_axe", 1),
        ("iron_ingot", 7),
        ("roast_meat", 6),
        // 遗迹残件（#5152）。
        ("ruin_scrap_casing", 1),
        ("ruin_scrap_valve", 1),
    ];
    let loot = loot.map(|(k, n)| (k.to_owned(), n));
    assert_eq!(contents(b, at), loot);

    // 再点一次不会重新装货。
    right_click(b, at);
    assert_eq!(contents(b, at), loot);

    // 在箱子窗口里整格拿走斧头，拿得到手。
    let data = b.chest(at).unwrap().unwrap();
    b.game.install_remote_chest(at, &data).unwrap();
    let axe = b.items.id("iron_axe").unwrap();
    let chest = b.game.chest_at(at).unwrap();
    let slot = chest
        .read()
        .unwrap()
        .slots()
        .iter()
        .position(|s| s.is_some_and(|s| s.item == axe))
        .unwrap();
    let take = SlotOp {
        region: Region::Machine,
        kind: KIND_QUICK,
        slot: slot as u16,
        slot2: 0,
        button: 0,
        count: 1,
    };
    b.slots(Window::Container([at.x, at.y, at.z]), &[take])
        .unwrap();
    b.until("斧头进背包", |b| b.count("iron_axe") == 1).unwrap();
    assert_eq!(contents(b, at), loot[1..]);
}
/// 点一下 `cabinet`，返回服务端新说的话。
fn read(b: &mut Stepper, cabinet: [mw_world::Coord; 3]) -> Vec<String> {
    let at = visit(b, cabinet, "base:ruin_sealed_archive");
    b.net.told.clear();
    b.net.waypoints = None;
    right_click(b, at);
    b.until("读数和路标", |b| {
        !b.net.told.is_empty() && b.net.waypoints.is_some()
    })
    .unwrap();
    assert_eq!(
        b.game.block(at),
        Some(b.block_id("base:ruin_sealed_archive"))
    );
    b.net.told.clone()
}

/// 一行标题加每处矿床一行，写着矿名和坐标；同样的坐标进了本人的路标。
fn check(b: &Stepper, lines: &[String], marks: &[([i64; 3], &[&str])]) {
    assert_eq!(lines.len(), marks.len() + 1, "{lines:?}");
    assert!(
        lines[0].contains(&format!(" {} ", marks.len())),
        "{lines:?}"
    );
    let book = String::from_utf8_lossy(b.net.waypoints.as_deref().unwrap()).into_owned();
    for (line, ([x, y, z], ores)) in lines[1..].iter().zip(marks) {
        assert!(line.contains(&format!("{x} {y} {z}")), "{line}");
        for ore in *ores {
            let name = &b.items.get(b.items.id(ore).expect(ore)).name;
            assert!(line.contains(name.as_str()), "{line} 缺 {name}");
        }
        assert!(book.contains(&format!("{x} {z}")), "{book:?}");
    }
}

#[test]
fn a_clicked_archive_near_lists_three_deposits_and_marks_them() {
    let mut w = ruin_world();
    let b = &mut w.bench;
    let lines = read(b, [-37, 58, -458]);
    let marks: [([i64; 3], &[&str]); 3] = [
        ([-42, 53, -437], &["iron_ore"]),
        ([16, 51, -444], &["copper_ore"]),
        ([-138, 47, -403], &["iron_ore"]),
    ];
    check(b, &lines, &marks);
}

#[test]
fn a_clicked_archive_deep_names_the_companion_ore() {
    let mut w = ruin_world();
    let b = &mut w.bench;
    let lines = read(b, [-31, 43, -446]);
    check(b, &lines, &[([-42, 53, -437], &["iron_ore", "copper_ore"])]);
}
