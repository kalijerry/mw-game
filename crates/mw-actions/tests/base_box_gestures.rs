//! 箱子窗口里的双击凑堆（种类 7）和整理（种类 8）：联机由服务端照做，物品不增不减。
mod basekit;

use basekit::terrain::CHEST;
use basekit::*;
use mw_actions::{spec, Action, ContainerOp, OpKind};
use mw_world::Coord;

const BOX: [Coord; 3] = AHEAD;

fn run(w: &mut World, kind: u8, slot: u16) -> bool {
    let op = ContainerOp {
        kind,
        slot,
        count: 0,
    };
    let req = w.request(ME, Action::Container { pos: BOX, op });
    match w.exec(&req) {
        Ok(out) => {
            let kept = out
                .ledger
                .check_conservation(spec(OpKind::Container).allowed);
            assert!(kept.is_ok());
            true
        }
        Err(_) => false,
    }
}

fn setup() -> World {
    let mut w = World::new();
    w.put_block(BOX, CHEST);
    w.put_chest(BOX, &[]);
    w
}

fn item(name: &str, n: u32) -> Option<(String, u32)> {
    Some((name.to_owned(), n))
}

#[test]
fn double_click_pulls_one_cell_onto_the_cursor_up_to_a_stack() {
    let mut w = setup();
    w.set_cursor(ME, "dirt", 40);
    w.set_chest_slot(BOX, 3, "dirt", 30);
    assert!(run(&mut w, 7, 3));
    assert_eq!(w.cursor(ME), item("dirt", 64));
    assert_eq!(w.chest_slot(BOX, 3), item("dirt", 6));
    // 手上满了、别的东西、空手都不动。
    assert!(!run(&mut w, 7, 3));
    w.set_cursor(ME, "cobble", 1);
    assert!(!run(&mut w, 7, 3));
    w.set_cursor(ME, "dirt", 0);
    assert!(!run(&mut w, 7, 3));
    assert_eq!(w.chest_slot(BOX, 3), item("dirt", 6));
}

#[test]
fn sort_button_merges_and_orders_the_chest() {
    let mut w = setup();
    w.set_chest_slot(BOX, 5, "dirt", 40);
    w.set_chest_slot(BOX, 9, "cobble", 3);
    w.set_chest_slot(BOX, 20, "dirt", 30);
    assert!(run(&mut w, 8, 0));
    let got: Vec<_> = (0..4).map(|i| w.chest_slot(BOX, i)).collect();
    let dirt = [item("dirt", 64), item("dirt", 6)];
    assert!(got.windows(2).any(|p| p == dirt), "{got:?}");
    assert!(got.contains(&item("cobble", 3)), "{got:?}");
    assert_eq!(got[3], None);
    assert_eq!(w.chest_slot(BOX, 20), None);
    // 已经整理好的再点一次没有变化。
    assert!(!run(&mut w, 8, 0));
}
