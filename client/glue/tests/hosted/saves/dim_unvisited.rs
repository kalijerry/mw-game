//! 没去过的额外维度直接 `/dim` 过去：要能进去，也要能回来。
use crate::{world, World};
use mw_net_glue::Stepper;
use mw_world::{BlockPos, Coord};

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

#[test]
fn the_first_click_after_switching_dimension_works_without_moving() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    crate::creative(&mut b);
    b.hold("chest", 1).unwrap();
    b.command("/dim base:far".into(), |b| {
        b.game.active_dimension().as_str() == "base:far" && b.game.remote_ready()
    })
    .unwrap();
    // 不挪步：等几帧让人落稳，第一次右键就得放出方块。
    b.beats(40).unwrap();
    let chest = b.block_id("base:chest");
    let near = |b: &Stepper| {
        let feet = b.game.player().body.pos.as_vec3().floor();
        let at = BlockPos::new(feet.x as Coord, feet.y as Coord, feet.z as Coord);
        (-4..=4).any(|x| {
            (-4..=4).any(|z| (-3..=1).any(|y| b.game.block(at.offset([x, y, z])) == Some(chest)))
        })
    };
    let (me, origin) = (crate::feet(&b), b.at(0, 0, 0));
    let rel = [me.x - origin.x, me.y - origin.y, me.z - origin.z].map(|v| v as f32);
    b.aim([rel[0] + 0.5, rel[1], rel[2] + 2.5]);
    b.net.outcomes.clear();
    b.click().unwrap();
    b.beats(5).unwrap();
    let placed = near(&b);
    let feet = b.game.player().body.pos;
    assert!(
        placed,
        "脚下 {feet:?} 回执 {:?} {:?}",
        b.net.outcomes, b.notices
    );
}

#[test]
fn dying_elsewhere_without_a_bed_respawns_at_the_world_spawn() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    let home = b.game.player().body.pos;
    b.command("/dim base:far".into(), |b| {
        b.game.active_dimension().as_str() == "base:far" && b.game.remote_ready()
    })
    .unwrap();
    b.beats(20).unwrap();
    b.command("/kill".into(), |b| b.net.died.is_some()).unwrap();
    assert!(b.game.request_remote_respawn());
    b.until("回到主世界", |b| {
        b.game.active_dimension().is_main() && b.game.remote_ready() && !b.game.vitals_view().dead
    })
    .unwrap();
    b.beats(40).unwrap();
    let back = b.game.player().body.pos;
    assert!(
        (back - home).length() < 3.0,
        "出生点 {home:?}，重生在 {back:?}"
    );
}
