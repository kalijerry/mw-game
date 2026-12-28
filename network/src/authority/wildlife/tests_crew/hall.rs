//! 照厂房图纸搭：服务端按同一份图纸派工，整机连占位格一起落地；有东西挡着就不开工。

use super::*;
use crate::authority::block_table::reference;
use mw_coord::coord;
use mw_factory_host::{HallPrint, HALL_PRINTS};
use mw_world::body::{cells_of, home_of};
use mw_world::{BlockAccess, BlockPos, BlockRegistry};

const PRINT: u8 = 2;

fn print() -> &'static HallPrint {
    HALL_PRINTS[usize::from(PRINT)]
}

/// 平地上放好终端，方块表带上参考表里的全部方块，外加图纸用到的。
fn site() -> AuthorityState {
    let known = reference().unwrap();
    let all = (0..known.len()).filter_map(|i| known.def(BlockId(i as u32)));
    let all = all.filter_map(|d| d.name.strip_prefix("base:"));
    let mut names = NAMES.to_vec();
    let used = HALL_PRINTS.iter().map(|p| p.terminal_block);
    let used = used.chain(print().layout().into_values());
    for name in all.chain(used) {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let mut st = host_with(3, &names);
    creative(&mut st, P);
    let terminal = format!("base:{}", print().terminal_block);
    let terminal = st.catalog.block_table.id(&terminal).unwrap();
    st.land_bulk(&group(&[(POST_AT, terminal)])).unwrap();
    st
}

struct Look<'a>(&'a AuthorityState);

impl BlockAccess for Look<'_> {
    fn block(&self, p: BlockPos) -> Option<BlockId> {
        self.0.block_at([p.x, p.y, p.z])
    }
}

#[test]
fn the_whole_hall_lands_with_its_big_machines_in_one_piece() {
    let mut st = site();
    let order = Order::Raise {
        print: PRINT,
        turn: 0,
    };
    send(&mut st, P, 1, order).unwrap();
    assert!(st.crew_unbuilt(P) > 1_000, "{}", told(&st, P));
    for _ in 0..4_000 {
        if st.crew_unbuilt(P) == 0 {
            break;
        }
        run(&mut st, 1);
    }
    assert_eq!(st.crew_unbuilt(P), 0, "{}", told(&st, P));
    let ground = st.crew_ground().unwrap();
    let (reg, look) = (ground.blocks(), Look(&st));
    let at = BlockPos::new(POST_AT[0], POST_AT[1], POST_AT[2]);
    let plan = print().plan(reg, at, 0, |p| look.block(p)).unwrap();
    assert_eq!(plan.gaps().count(), 0);
    let mut parts = 0;
    for cell in &plan.cells {
        for part in cells_of(reg, cell.pos, cell.expected[0]) {
            let home = home_of(&look, reg, part).map(|h| h.0);
            assert_eq!(home, Some(cell.pos), "{part:?} 没有占位");
            parts += 1;
        }
    }
    assert!(parts > 100, "{parts}");
}

#[test]
fn something_in_the_way_or_the_wrong_terminal_is_refused() {
    let mut st = site();
    let order = |print| Order::Raise { print, turn: 0 };
    assert!(send(&mut st, P, 1, order(0)).is_err(), "芯片厂房的图纸");
    // 图上的外墙角放着一只箱子。
    let corner = [0, 1, 2].map(|i| POST_AT[i] - coord(print().terminal[i]));
    st.land_bulk(&group(&[(corner, CHEST)])).unwrap();
    assert!(send(&mut st, P, 2, order(PRINT)).is_err());
    assert!(told(&st, P).contains("被挡住"), "{}", told(&st, P));
    assert_eq!(st.crew_unbuilt(P), 0);
}

/// 没有工程仓时：创造模式照样整座放下，生存模式不开工。
#[test]
fn only_survival_needs_a_depot() {
    let order = Order::Raise {
        print: PRINT,
        turn: 0,
    };
    let mut st = site();
    st.land_bulk(&group(&[(DEPOT_AT, AIR)])).unwrap();
    send(&mut st, P, 1, order.clone()).unwrap();
    assert!(
        told(&st, P).contains("创造模式直接搭建"),
        "{}",
        told(&st, P)
    );
    let mut st = site();
    st.land_bulk(&group(&[(DEPOT_AT, AIR)])).unwrap();
    let mut core = st.players.core(P).unwrap().clone();
    core.mode = Mode::Survival;
    st.players.state.insert(P.0, core, 0);
    assert!(send(&mut st, P, 1, order).is_err());
    assert!(told(&st, P).contains("没有工程仓"), "{}", told(&st, P));
}

/// 生存里整座照图搭要仓里有施工机器人。
#[test]
fn a_survival_hall_needs_a_builder_in_the_depot() {
    let order = Order::Raise {
        print: PRINT,
        turn: 0,
    };
    let mut st = site();
    super::robots::know_factory_goods(&mut st);
    let mut core = st.players.core(P).unwrap().clone();
    core.mode = Mode::Survival;
    st.players.state.insert(P.0, core, 0);
    assert!(send(&mut st, P, 1, order.clone()).is_err());
    assert!(told(&st, P).contains("施工机器人"), "{}", told(&st, P));
    put_stock(&mut st, mw_crew::BUILDER_ITEM, 1);
    // 这张测试物品表放不了整座厂房的方块，走到那一步说明机器人这关过了。
    assert!(send(&mut st, P, 2, order).is_err());
    assert!(told(&st, P).contains("不能放置"), "{}", told(&st, P));
}
