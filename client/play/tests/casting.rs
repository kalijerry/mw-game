//! 砂床拆掉重放是一张平的。其余用例在 `client/glue/tests/hosted/factory/casting.rs`；
//! 这一项本地服务还做不到，先留在旧单机。

use mw_items::{ItemStack, PlayerInv};
use mw_play::casting::CastingEdit;
use mw_play::{default_items, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, Coord};

fn open() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open(None, 2026, cfg).unwrap();
    for _ in 0..300 {
        game.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    game
}

fn put(game: &mut VoxelGame, at: BlockPos, name: &str) {
    let id = game.registry().lookup(name).unwrap();
    game.set_block(at, id).unwrap();
}

/// 能一锅浇满三件工具的槽。
fn carve(game: &mut VoxelGame, at: BlockPos) {
    let lines = [
        ((1, 8), (16, 8)),
        ((9, 5), (9, 7)),
        ((16, 5), (16, 7)),
        ((12, 9), (12, 10)),
    ];
    for ((x0, y0), (x1, y1)) in lines {
        for y in y0..=y1 {
            for x in x0..=x1 {
                game.edit_casting(at, CastingEdit::Dig((x, y), true));
            }
        }
    }
}

#[test]
fn a_replaced_bed_is_flat_but_the_craft_is_remembered() {
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let id = |k: &str| items.id(k).unwrap();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let mut game = open();
    let p = game.player().body.pos;
    let at = BlockPos::new(p.x as Coord + 2, p.y as Coord + 2, p.z as Coord);
    put(&mut game, at, "base:casting_bed");
    put(&mut game, at.offset([1, -1, 0]), "base:stone");
    put(&mut game, at.offset([1, 0, 0]), "base:campfire_tin");
    s.inv
        .inv
        .set(0, Some(ItemStack::new(id("copper_ingot"), 16)));
    s.inv.inv.set(1, Some(ItemStack::new(id("tin_ore"), 4)));
    carve(&mut game, at);
    game.edit_casting(at, CastingEdit::Tin(1));
    assert!(game.pour_casting(at, &mut s).unwrap().done());

    put(&mut game, at, "base:stone");
    game.frame(&FrameInput::default(), 0.05);
    put(&mut game, at, "base:casting_bed");
    assert_eq!(game.casting_bed(at).cut().count(), 0);
    assert!(game.edit_casting(at, CastingEdit::Recall));
}
