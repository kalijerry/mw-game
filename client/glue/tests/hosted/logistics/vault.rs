//! 库网终端：经盘架存取、重开后盘和联网都在、外接口旁的箱子、手持工具。
use super::vault_kit::*;
use crate::{view as near, world, World};
use mw_net::RemotePage;
use mw_net_glue::Stepper;
use mw_player::FrameInput;
use mw_world::{BlockPos, AIR};

const RACK_LINE_TERM: [([i32; 3], &str); 3] = [
    ([0, 0, 0], "base:vault_rack"),
    ([1, 0, 0], "base:vault_line_light"),
    ([2, 0, 0], "base:vault_term"),
];
const BASE: [i32; 3] = [-1, 0, 2];

fn at(b: &Stepper, dx: i32, dy: i32) -> BlockPos {
    b.at(BASE[0] + dx, BASE[1] + dy, BASE[2])
}

#[test]
fn a_terminal_stores_and_takes_and_the_disk_survives_reopening() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    build(&mut b, BASE, &RACK_LINE_TERM);
    let (rack, term) = (at(&b, 0, 0), at(&b, 2, 0));
    b.hold("dirt", 64).unwrap();
    assert!(put(&mut b, term, "dirt", 5).is_err(), "空盘架什么都收不下");
    assert!(view(&mut b, term).lines.is_empty());

    insert_disk(&mut b, rack, "vault_disk_1", 3);
    put(&mut b, term, "dirt", 64).unwrap();
    b.until("存完", |b| b.count("dirt") == 0).unwrap();
    stock(&mut b, term, "stone", 6);
    assert_eq!(stored(&mut b, term, "dirt"), 64);
    take(&mut b, term, "dirt", 60).unwrap();
    b.until("取到手", |b| b.count("dirt") == 60).unwrap();
    assert_eq!(stored(&mut b, term, "dirt"), 4);
    assert_eq!(disk(&mut b, rack, 3).unwrap().1, 10);
    b.close(&dir).unwrap();

    let mut b = Stepper::open(&dir, near()).unwrap();
    b.beats(20).unwrap();
    assert_eq!(
        disk(&mut b, rack, 3),
        Some(("vault_disk_1".into(), 10)),
        "盘还在盘架里"
    );
    assert_eq!(stored(&mut b, term, "dirt"), 4, "读档后重新联网");
    assert_eq!(stored(&mut b, term, "stone"), 6);
}

#[test]
fn a_held_disk_right_clicked_on_a_rack_goes_into_the_first_empty_bay() {
    let mut w = world(2026);
    let b = &mut w.bench;
    build(b, BASE, &RACK_LINE_TERM);
    let rack = at(b, 0, 0);
    insert_disk(b, rack, "vault_disk_1", 0);
    b.hold("vault_disk_1", 1).unwrap();
    let held = b.inv.held();
    assert!(b.game.online_rack_takes(rack, held));
    assert!(!b.game.online_rack_takes(at(b, 2, 0), held), "终端照常开窗");
    let Some(RemotePage::Drive(bays)) = view(b, rack).page else {
        panic!("不是盘架窗口");
    };
    let (bay, note) = b.game.online_disk_bay(&bays);
    assert_eq!(bay, Some(1));
    assert_eq!(note, mw_play::i18n::tr("play.vault.disk_inserted"));
    let full = vec![bays[0].clone(); bays.len()];
    assert_eq!(b.game.online_disk_bay(&full).0, None, "盘架满了不插");
}

#[test]
fn a_chest_beside_the_external_port_is_part_of_the_network() {
    let mut w = world(2026);
    let b = &mut w.bench;
    // 盘架里先不插盘：只靠外接的箱子也能用。
    build(b, BASE, &RACK_LINE_TERM);
    build(
        b,
        BASE,
        &[
            ([1, 1, 0], "base:vault_port_ext"),
            ([1, 2, 0], "base:chest"),
        ],
    );
    let (rack, term, chest) = (at(b, 0, 0), at(b, 2, 0), at(b, 1, 2));
    fill(b, chest, "dirt", 10);
    assert_eq!(total(b, term), 10);

    take(b, term, "dirt", 4).unwrap();
    assert_eq!((in_chest(b, chest, "dirt"), total(b, term)), (6, 6));
    put(b, term, "dirt", 3).unwrap();
    assert_eq!(total(b, term), 9);

    // 插上盘后：存入先进盘，取出先拿盘里的。
    insert_disk(b, rack, "vault_disk_1", 0);
    b.until("手上剩一个", |b| b.count("dirt") == 1).unwrap();
    b.hold("dirt", 4).unwrap();
    put(b, term, "dirt", 5).unwrap();
    assert_eq!((in_chest(b, chest, "dirt"), total(b, term)), (9, 14));
    take(b, term, "dirt", 7).unwrap();
    assert_eq!((in_chest(b, chest, "dirt"), total(b, term)), (7, 7));

    // 拆掉外接口，箱子里的不再算数，东西还在箱子里。
    let port = [BASE[0] + 1, BASE[1] + 1, BASE[2]];
    b.set(port, "base:air").unwrap();
    b.beats(20).unwrap();
    assert_eq!((in_chest(b, chest, "dirt"), total(b, term)), (7, 0));
}

/// 低头右键一次，返回这次听到和看到的话。
fn use_tool(b: &mut Stepper, tool: &str, near: BlockPos) -> Vec<String> {
    b.hold(tool, 1).unwrap();
    b.beats(2).unwrap();
    b.net.told.clear();
    b.notices.clear();
    b.click().unwrap();
    b.beats(5).unwrap();
    b.sync(near).unwrap();
    let mut said = std::mem::take(&mut b.notices);
    said.append(&mut b.net.told);
    said
}

#[test]
fn probe_wrench_cutter_and_compass_work_on_the_block_in_front() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.frame(FrameInput {
        mouse_delta: glam::Vec2::new(0., 4000.),
        ..Default::default()
    });
    let below = b.at(0, -1, 0);
    build(b, [0, -1, 0], &[([0, 0, 0], "base:vault_rack")]);
    let said = use_tool(b, "vault_tool_probe", below);
    assert!(
        said.iter().any(|t| t.starts_with("没接上库网：六个面")),
        "{said:?}"
    );
    assert!(matches!(view(b, below).page, Some(RemotePage::Drive(_))));

    // 扳手拆下收进背包。扳手是在快捷栏里换手拿的。
    use_tool(b, "vault_tool_wrench", below);
    assert_eq!(b.game.block(below), Some(AIR));
    b.beats_until("拆下的盘架进了背包", 100, |b| {
        b.count("vault_rack") == 1
    })
    .unwrap();

    build(b, [0, -1, 0], &[([0, 0, 0], "base:vault_crystal_block")]);
    use_tool(b, "vault_tool_cutter", below);
    assert_eq!(
        b.game.block(below),
        Some(b.block_id("base:vault_crystal_ribbed"))
    );

    build(b, [6, -1, 0], &[([0, 0, 0], "base:vault_ore_resonite")]);
    let said = use_tool(b, "vault_tool_compass", below);
    assert!(
        said.iter().any(|t| t.starts_with("最近的共鸣矿")),
        "{said:?}"
    );
}
