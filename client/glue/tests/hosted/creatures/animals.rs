//! 牲畜：跟着手里的饲料走、出不了墙；掉进水里浮着游回岸（#3351）。
use super::motion::{catch_up, pose, summon};
use crate::world;
use mw_net_glue::Stepper;
use mw_play::ANIMAL_DAIRY_KIND;
use mw_player::FrameInput;
use mw_world::Coord;

/// 按 `block_at` 铺好一片场地。指令成批发出，每批等方块到手。
fn build(
    b: &mut Stepper,
    height: std::ops::Range<i32>,
    block_at: impl Fn(i32, i32, i32) -> &'static str,
) {
    let mut todo = Vec::new();
    // 自下而上：水格的池底和池壁先于水放好。
    for dy in height {
        for (dx, dz) in (-9..=9).flat_map(|x| (-9..=9).map(move |z| (x, z))) {
            let pos = b.at(dx, dy, dz);
            let name = block_at(dx, dy, dz);
            let id = b.block_id(name);
            if b.game.block(pos) != Some(id) {
                todo.push((pos, id, name));
            }
        }
    }
    for batch in todo.chunks(64) {
        for &(pos, _, name) in batch {
            let line = format!("/setblock {} {} {} {name}", pos.x, pos.y, pos.z);
            b.net.server_command(line);
        }
        b.until("场地铺好", |b| {
            batch
                .iter()
                .all(|&(pos, id, _)| b.game.block(pos) == Some(id))
        })
        .unwrap();
    }
}

/// 生物离出生点玩家的水平距离，米。
fn gap(b: &Stepper, id: u64) -> f32 {
    let p = pose(b, id).0;
    let me = b.game.player().body.pos;
    (p[0] as f32 / 1_000.0 - me.x as f32).hypot(p[2] as f32 / 1_000.0 - me.z as f32)
}

#[test]
fn animals_follow_fodder_and_stay_inside_walls() {
    let mut w = world(2026);
    let b = &mut w.bench;
    // 一块四面有墙的平地。
    build(b, -1..3, |dx, dy, dz| {
        if dy < 0 || dx.abs() == 9 || dz.abs() == 9 {
            "base:stone"
        } else {
            "base:air"
        }
    });
    let (id, mm) = summon(b, ANIMAL_DAIRY_KIND, [6, 0, 0]);
    b.hold("fodder", 1).unwrap();
    let before = gap(b, id);
    b.beats(200).unwrap();
    catch_up(b);
    let after = gap(b, id);
    assert!(
        before > 4.0 && after < 2.6,
        "应该走过来：{before} → {after}"
    );

    // 放下饲料后自己闲逛，走多久都出不了墙。
    b.frame(FrameInput {
        slot_key: Some(8),
        ..Default::default()
    });
    b.settle().unwrap();
    let middle = b.at(0, 0, 0);
    for _ in 0..30 {
        b.beats(40).unwrap();
        catch_up(b);
        let p = pose(b, id).0;
        let dx = p[0].div_euclid(1_000) - middle.x;
        let dz = p[2].div_euclid(1_000) - middle.z;
        assert!(
            dx.abs() <= 9 && dz.abs() <= 9 && p[1] == mm[1],
            "出了墙：{p:?}"
        );
    }
}

#[test]
fn a_cow_over_water_sinks_in_and_swims_ashore() {
    let mut w = world(2026);
    let b = &mut w.bench;
    // 石台中间挖一个三格深的水池，水面与岸齐平。
    build(b, -4..4, |dx, dy, dz| {
        let pool = (dx - 5).abs() <= 2 && dz.abs() <= 2;
        match dy {
            -4 => "base:stone",
            -3..=-1 if pool => "base:water",
            -3..=-1 => "base:stone",
            _ => "base:air",
        }
    });
    let (id, _) = summon(b, ANIMAL_DAIRY_KIND, [5, 2, 0]);
    let bank = b.at(0, 0, 0).y * 1_000;
    let mut lowest = Coord::MAX;
    for _ in 0..20 {
        b.beats(5).unwrap();
        catch_up(b);
        lowest = lowest.min(pose(b, id).0[1]);
    }
    b.beats(300).unwrap();
    catch_up(b);
    let end = pose(b, id).0;
    assert!(
        lowest < bank - 400,
        "没有沉进水里：最低 {lowest}，岸面 {bank}"
    );
    let dx = end[0].div_euclid(1_000) - b.at(5, 0, 0).x;
    let dz = end[2].div_euclid(1_000) - b.at(0, 0, 0).z;
    assert!(
        end[1] == bank && (dx.abs() > 2 || dz.abs() > 2),
        "没有上岸：{end:?}，岸面 {bank}"
    );
}
