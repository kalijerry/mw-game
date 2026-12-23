//! 联机也要说低饱食：档位变差时说一次，饿着按疾跑再说一次。

use super::tests::remote;
use crate::survival::{Mode, Survival};
use mw_items::PlayerInv;
use mw_player::FrameInput;
use mw_world::{Chunk, ChunkPos};

#[test]
fn a_low_bar_is_announced_and_sprinting_refused() {
    let mut game = remote();
    game.apply_remote_spawn([8.5, 8., 8.5]);
    for x in -1..=1 {
        for y in -1..=1 {
            for z in -1..=1 {
                game.apply_remote_chunk(ChunkPos::new(x, y, z), Chunk::default());
            }
        }
    }
    assert!(game.remote_ready());
    let (items, _) = crate::default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let sprint = FrameInput {
        sprint_pressed: true,
        ..Default::default()
    };
    game.apply_remote_status("\nstandard 6");
    let out = game.frame_with(&sprint, 0.05, &mut s);
    let low = crate::i18n::tr("play.hunger.low_no_sprint");
    assert!(out.notices.contains(&low), "{:?}", out.notices);
    game.apply_remote_status("\nstandard 0");
    let out = game.frame_with(&Default::default(), 0.05, &mut s);
    let starving = crate::i18n::tr("play.hunger.starving");
    assert!(out.notices.contains(&starving), "{:?}", out.notices);
}
