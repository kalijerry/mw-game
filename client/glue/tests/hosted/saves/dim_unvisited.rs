//! 没去过的额外维度直接 `/dim` 过去：要能进去，也要能回来。
use crate::{world, World};

#[test]
fn an_unvisited_dimension_can_be_entered_and_left() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    for dim in ["base:far", "base:overworld"] {
        b.command(format!("/dim {dim}"), |b| {
            b.game.active_dimension().as_str() == dim && b.game.remote_ready()
        })
        .unwrap();
        b.beats(20).unwrap();
    }
}
