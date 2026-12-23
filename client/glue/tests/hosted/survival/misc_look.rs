//! 准星信息：方块、箱子、追加行和掉落物。内容由服务端给。
use super::misc_blast_kit::put;
use super::misc_flat::flat;
use super::misc_window_kit::{look_in, stash};
use super::throws::throw;
use mw_net_glue::Stepper;
use mw_play::LookLine;
use mw_player::{CellVec, Hit};
use mw_world::BlockPos;

/// 要看的那一格，相对出生点。
const AT: [i32; 3] = [2, 4, 0];

fn hit_at(p: BlockPos) -> Option<Hit> {
    Some(Hit {
        cell: CellVec::new(p.x, p.y, p.z),
        normal: CellVec::Y,
        distance: 2.0,
    })
}

fn spot(b: &Stepper) -> BlockPos {
    b.at(AT[0], AT[1], AT[2])
}

#[test]
fn plain_blocks_show_only_title_and_id_until_expanded() {
    let mut w = flat(7);
    let b = &mut w.bench;
    put(b, AT, "base:stone");
    let at = spot(b);
    let info = b.game.look_info(hit_at(at), false).unwrap();
    // 简要视图：标题行、标识行，再加石头的采集需求行；挖掘与属性行要展开才有。
    assert_eq!(info.lines.len(), 3);
    assert_eq!(info.lines[1], "base:stone · 来源 base");
    assert!(info.lines[2].starts_with("采集："));
    assert!(!info.lines.iter().any(|l| l.starts_with("挖掘")));
    assert!(b.game.look_info(hit_at(at), true).unwrap().lines.len() > 2);
}

#[test]
fn a_chest_shows_its_fill_and_top_contents_when_expanded() {
    let mut w = flat(7);
    let b = &mut w.bench;
    // 放在地面上，手够得着。
    put(b, [2, 1, 0], "base:chest");
    let at = b.at(2, 1, 0);
    b.hold("dirt", 9).unwrap();
    stash(b, at, "dirt");
    b.game.look_info(hit_at(at), false).unwrap();
    assert_eq!(b.game.take_looked_chest(), Some(at), "记下要问这一只");
    look_in(b, at);
    let info = b.game.look_info(hit_at(at), false).unwrap();
    assert!(
        info.lines.iter().any(|l| l.starts_with("容量 1 / ")),
        "{:?}",
        info.lines
    );
    let more = b.game.look_info(hit_at(at), true).unwrap();
    assert!(
        more.lines.iter().any(|l| l.ends_with("× 9")),
        "{:?}",
        more.lines
    );
}

#[test]
fn other_modules_can_register_extra_lines() {
    let mut w = flat(7);
    let b = &mut w.bench;
    put(b, AT, "base:stone");
    let at = spot(b);
    b.game.add_look_provider(Box::new(|t| {
        vec![
            LookLine::brief(format!("来自测试：{}", t.id)),
            LookLine::detail("只在展开时显示"),
        ]
    }));
    let info = b.game.look_info(hit_at(at), false).unwrap();
    assert!(info.lines.contains(&"来自测试：base:stone".to_string()));
    assert!(!info.lines.contains(&"只在展开时显示".to_string()));
    assert!(b
        .game
        .look_info(hit_at(at), true)
        .unwrap()
        .lines
        .contains(&"只在展开时显示".to_string()));
}

#[test]
fn a_dropped_item_on_the_ray_is_described() {
    let mut w = flat(7);
    let b = &mut w.bench;
    b.hold("dirt", 3).unwrap();
    b.aim([2.5, 2.5, 0.5]);
    let slot = b.inv.selected as u8;
    throw(b, slot, 3).unwrap();
    b.beats(40).unwrap();
    let dirt = b.items.id("dirt").unwrap().0;
    b.until("丢在地上", |b| {
        b.game.loose_items().any(|d| d.item == dirt && d.count == 3)
    })
    .unwrap();
    let p = b.game.loose_items().find(|d| d.item == dirt).unwrap().pos;
    let eye = [p[0], p[1] + 0.15, p[2] - 5.0];
    let info = b
        .game
        .look_drop(eye, [0.0, 0.0, 1.0], 6.0, true)
        .expect("射线擦过掉落物");
    assert_eq!(info.lines[1], "base:dirt · 来源 base");
    assert!(
        info.lines.contains(&"数量 3".to_string()),
        "{:?}",
        info.lines
    );
    assert!(b
        .game
        .look_drop(eye, [0.0, 0.0, -1.0], 6.0, false)
        .is_none());
    assert!(b.game.look_drop(eye, [0.0, 0.0, 1.0], 2.0, false).is_none());
}
