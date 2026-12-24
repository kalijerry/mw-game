//! `/dim` 换维：落得稳、两边互不相干、回到离开处；床和重生点带着维度，重开还在（#3351）。
use crate::{feet, view, world, World};
use mw_net_glue::Stepper;
use mw_world::{coord, BlockPos, BlockRegistry};

const NETHER: &str = "base:nether";

fn dim(b: &mut Stepper, name: &str, full: &'static str) {
    b.command(format!("/dim {name}"), |b| {
        b.game.active_dimension().as_str() == full && b.game.remote_ready()
    })
    .unwrap();
    b.beats(40).unwrap();
}

fn here(b: &Stepper) -> [f64; 3] {
    b.game.player().body.pos.to_array()
}

fn close_to(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() < 0.5)
}

/// 脚下实心、身体两格是空气。
fn assert_safe_stand(b: &Stepper) {
    let p = feet(b);
    let reg = b.game.registry();
    let at = |dy: i32| {
        let cell = BlockPos::new(p.x, p.y + coord(dy), p.z);
        b.game.block(cell).expect("已载入")
    };
    assert!(reg.is_solid(at(-1)) && !reg.is_liquid(at(-1)), "脚下 {p:?}");
    for dy in [0, 1] {
        assert!(
            !reg.is_solid(at(dy)) && !reg.is_liquid(at(dy)),
            "身体 {p:?}+{dy}"
        );
    }
}

fn put(b: &mut Stepper, pos: BlockPos, name: &str) {
    let id = b.block_id(name);
    if b.game.block(pos) == Some(id) {
        return;
    }
    let line = format!("/setblock {} {} {} {name}", pos.x, pos.y, pos.z);
    b.command(line, |b| b.game.block(pos) == Some(id)).unwrap();
}

#[test]
fn switching_lands_safely_keeps_worlds_apart_and_returns_to_where_you_left() {
    let World {
        bench: mut b, _tmp, ..
    } = world(937);
    let home = here(&b);
    b.set([2, 1, 0], "base:glass").unwrap();
    let marked = b.at(2, 1, 0);

    dim(&mut b, "nether", NETHER);
    assert_safe_stand(&b);
    // 落点在水边时人会被水推一小段，停稳了再记。
    b.beats(200).unwrap();
    let there = here(&b);
    assert_ne!(b.game.block(marked), Some(b.block_id("base:glass")));

    dim(&mut b, "overworld", "base:overworld");
    assert!(close_to(here(&b), home), "{home:?} {:?}", here(&b));
    assert_eq!(b.game.block(marked), Some(b.block_id("base:glass")));
    dim(&mut b, "nether", NETHER);
    assert!(close_to(here(&b), there), "{there:?} {:?}", here(&b));

    let seen = b.net.replies.len();
    b.command("/dim Bad:Name:x".into(), |b| b.net.replies.len() > seen)
        .unwrap();
    assert!(!b.net.replies.last().unwrap().0);
    assert_eq!(b.game.active_dimension().as_str(), NETHER);
}

#[test]
fn a_bed_in_another_dimension_brings_you_back_there_after_reopening() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(937);
    let home = here(&b);
    dim(&mut b, "nether", NETHER);
    // 下层的落点离主世界出生点很远，按脚下摆一张床。
    let at = feet(&b);
    let bed = BlockPos::new(at.x + coord(2), at.y, at.z);
    put(&mut b, bed.offset([0, -1, 0]), "base:stone");
    put(&mut b, bed.offset([0, 1, 0]), "base:air");
    put(&mut b, bed, "base:bed");
    let origin = b.at(0, 0, 0);
    let rel = [bed.x - origin.x, bed.y - origin.y, bed.z - origin.z].map(|v| v as f32);
    b.aim([rel[0] + 0.5, rel[1] + 0.4, rel[2] + 0.5]);
    b.click().unwrap();
    b.beats(10).unwrap();
    dim(&mut b, "overworld", "base:overworld");
    b.close(&dir).unwrap();

    let mut b = Stepper::open(&dir, view()).unwrap();
    b.beats(40).unwrap();
    assert!(b.game.active_dimension().is_main());
    assert!(close_to(here(&b), home));
    b.command("/kill".into(), |b| b.net.died.is_some()).unwrap();
    assert!(b.game.request_remote_respawn());
    b.until("回到下层的床上", |b| {
        b.game.active_dimension().as_str() == NETHER && !b.game.vitals_view().dead
    })
    .unwrap();
    b.beats(40).unwrap();
    let back = here(&b);
    let (x, z) = (bed.x as f64 + 0.5, bed.z as f64 + 0.5);
    assert!((back[0] - x).hypot(back[2] - z) < 0.6, "{bed:?} {back:?}");
}
