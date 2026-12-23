//! 联机放置的点击信息：点哪个方块的哪一面、什么环境、哪只手。

use super::tests::remote;
use crate::Hand;
use mw_player::CellVec;
use mw_world::{BlockPos, BlockRegistry, Coord};

fn hit(cell: [Coord; 3], normal: [Coord; 3]) -> mw_player::Hit {
    mw_player::Hit {
        cell: CellVec::from_array(cell),
        normal: CellVec::from_array(normal),
        distance: 2.0,
    }
}

#[test]
fn placement_click_is_the_clicked_block_face_and_environment_code() {
    let game = remote();
    let stone = game.registry.lookup("base:stone").unwrap();
    let cam = game.player().camera();
    let at = BlockPos::new(4, 3, 3);
    // 点在 (4,2,3) 的顶面，放进 (4,3,3)。
    let click = game
        .remote_click(
            at,
            hit([4, 2, 3], [0, 1, 0]),
            &cam,
            (Some(stone), Hand::Main),
            stone,
        )
        .unwrap();
    assert_eq!((click.pos, click.face), ([4, 2, 3], 2));
    let ctx = game.placement_ctx(hit([4, 2, 3], [0, 1, 0]), &cam);
    assert_eq!(click.look, ctx.to_code());
    // 点在可替换方块上：放进被点的那一格，点击格取它背面的邻格。
    let inside = game
        .remote_click(
            at,
            hit([4, 3, 3], [0, 1, 0]),
            &cam,
            (Some(stone), Hand::Main),
            stone,
        )
        .unwrap();
    assert_eq!((inside.pos, inside.face), ([4, 2, 3], 2));
    // 放置格与点击不相邻、手里没有方块、变体对不上：退回按名字放置。
    assert!(game
        .remote_click(
            at,
            hit([9, 2, 3], [0, 1, 0]),
            &cam,
            (Some(stone), Hand::Main),
            stone
        )
        .is_none());
    assert!(game
        .remote_click(
            at,
            hit([4, 2, 3], [0, 1, 0]),
            &cam,
            (None, Hand::Main),
            stone
        )
        .is_none());
    let sand = game.registry.lookup("base:sand").unwrap();
    assert!(game
        .remote_click(
            at,
            hit([4, 2, 3], [0, 1, 0]),
            &cam,
            (Some(stone), Hand::Main),
            sand
        )
        .is_none());
}
