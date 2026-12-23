//! 炸药：设备不坏、帧率无关、点燃后存档续炸、爆炸只报一次。
//! 受伤与否见服务端 `players_near_the_blast_are_hurt_and_far_ones_are_not`。
use super::misc_blast_kit::{add, cells, charges, holes, is, put, site};
use super::misc_flat::{flat, wide};
use crate::{creative, right_click, World};
use mw_net_glue::Stepper;
use mw_player::FrameInput;
use mw_world::{Chunk, ChunkPos, LocalPos, AIR};

#[test]
fn a_lit_charge_digs_a_crater_and_the_same_one_at_any_frame_rate() {
    let mut seen = Vec::new();
    for extra in [0, 1, 4] {
        let mut w = flat(5);
        let b = &mut w.bench;
        let p = [20, -3, 20];
        site(b, p);
        for dx in 0..3 {
            put(b, add(p, [dx, 0, 0]), "base:tnt");
        }
        // 旁边一片会塌的沙子，里面隔几格埋着接力的炸药：沙子落到哪会影响后面炸到哪。
        for d in cells(-9..=9, -2..=2, -9..=-3) {
            let relay = d[1] == 0 && d[0] % 3 == 0 && d[2] % 3 == 0;
            let block = if relay { "base:tnt" } else { "base:sand" };
            put(b, add(p, d), block);
        }
        b.beats(2).unwrap();
        // 拉杆只挨着第一块炸药。
        put(b, add(p, [-1, 0, 0]), "base:lever_on");
        // 引信、冲击波和掉落的方块都按拍走完；每拍之间客户端多走几帧。
        for _ in 0..200 {
            b.beats(1).unwrap();
            for _ in 0..extra {
                b.frame(FrameInput::default());
            }
        }
        seen.push(holes(b, p));
    }
    assert!(seen[0].len() > 30, "炸出一个坑：{}", seen[0].len());
    assert!(seen[0] == seen[1] && seen[1] == seen[2], "坑与帧率无关");
}

#[test]
fn chests_machines_and_bedrock_stay_while_planks_go() {
    let mut w = flat(5);
    let b = &mut w.bench;
    let p = [20, -2, 20];
    let at = |d| add(p, d);
    for (d, name) in [
        ([1, 0, 0], "base:planks"),
        ([-1, 0, 0], "base:chest"),
        ([0, 0, 0], "base:tnt"),
        ([0, 0, 1], "base:furnace"),
        ([0, 0, -1], "base:plank_slab"),
    ] {
        put(b, at(d), name);
    }
    b.beats(2).unwrap();
    put(b, at([0, 1, 0]), "base:lever_on");
    b.beats_until("起爆", 200, |b| charges(b, &[p]) == 0)
        .unwrap();
    b.beats(40).unwrap();
    holes(b, p);
    assert!(is(b, at([1, 0, 0]), "base:air"), "木板炸掉");
    assert!(is(b, at([0, 0, -1]), "base:air"), "台阶炸掉");
    assert!(is(b, at([-1, 0, 0]), "base:chest"));
    assert!(is(b, at([0, 0, 1]), "base:furnace"));
}

#[test]
fn a_save_made_while_the_fuse_burns_blows_up_after_loading() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = flat(5);
    creative(&mut b);
    b.hold("torch", 1).unwrap();
    let p = [1, 0, 0];
    put(&mut b, p, "base:tnt");
    b.aim([1.5, 1.0, 0.5]);
    let near = b.at(1, 0, 0);
    right_click(&mut b, near);
    assert!(is(&b, p, "base:tnt_lit"), "引信烧着");
    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, wide()).unwrap();
    super::misc_flat::loaded(&mut b, p);
    assert!(is(&b, p, "base:tnt_lit"), "存档时还没炸");
    b.beats_until("续炸", 200, |b| is(b, p, "base:air"))
        .unwrap();
    b.beats(10).unwrap();
    b.sync(near).unwrap();
    assert!(is(&b, add(p, [1, 0, 0]), "base:air"), "续炸也炸出坑");
}

#[test]
fn a_detonation_is_reported_once_for_the_sound() {
    let mut w = flat(5);
    let b = &mut w.bench;
    creative(b);
    b.hold("torch", 1).unwrap();
    put(b, [1, 0, 0], "base:tnt");
    assert_eq!(b.game.booms_after(0).1, []);
    b.aim([1.5, 1.0, 0.5]);
    let near = b.at(1, 0, 0);
    right_click(b, near);
    b.beats(100).unwrap();
    b.sync(near).unwrap();
    let (seen, booms) = b.game.booms_after(0);
    assert_eq!(booms.len(), 1);
    assert_eq!(booms[0].charges, 1);
    assert!((booms[0].at[0] - 1.5).abs() < 0.1);
    assert!(b.game.booms_after(seen).1.is_empty());
}

#[test]
fn a_lit_charge_reports_its_fuse_progress_until_it_blows() {
    let mut w = flat(5);
    let b = &mut w.bench;
    creative(b);
    b.hold("torch", 1).unwrap();
    let p = [1, 0, 0];
    put(b, p, "base:tnt");
    let cell = b.at(p[0], p[1], p[2]);
    let target = mw_player::CellVec::new(cell.x, cell.y, cell.z);
    assert!(b.game.fuses(4).is_empty(), "没点着时没有引信");
    b.aim([1.5, 1.0, 0.5]);
    right_click(b, cell);
    assert!(is(b, p, "base:tnt_lit"), "引信烧着");
    let mut first = 0;
    b.until("收到引信", |b| {
        if let Some((_, left)) = b.game.fuses(4).into_iter().find(|(at, _)| *at == target) {
            first = left;
            true
        } else {
            false
        }
    })
    .unwrap();
    assert!(first > 0, "剩余引信应大于 0：{first}");
    let mut later = first;
    b.beats(4).unwrap();
    b.until("剩余时间递减", |b| {
        if let Some((_, left)) = b.game.fuses(4).into_iter().find(|(at, _)| *at == target) {
            later = left;
            left < first
        } else {
            false
        }
    })
    .unwrap();
    assert!(later < first, "剩余引信应递减：{later} < {first}");
    b.beats_until("起爆", 200, |b| is(b, p, "base:air"))
        .unwrap();
    b.until("炸后清空", |b| b.game.fuses(4).is_empty()).unwrap();
}

/// 只喂客户端：区块直接装进画面这边。
#[test]
fn a_remote_update_that_removes_lit_charges_counts_as_a_blast() {
    let mut w = flat(5);
    let b = &mut w.bench;
    let (lit, pos) = (b.block_id("base:tnt_lit"), ChunkPos::new(0, 40, 0));
    let mut chunk = Chunk::filled(AIR);
    b.game.apply_remote_chunk(pos, chunk.clone());
    chunk.set(LocalPos { x: 1, y: 2, z: 3 }, lit);
    b.game.apply_remote_chunk(pos, chunk);
    assert!(b.game.booms_after(0).1.is_empty(), "摆上去不算炸");
    b.game.apply_remote_chunk(pos, Chunk::filled(AIR));
    let booms = b.game.booms_after(0).1;
    assert_eq!(booms.len(), 1);
    assert_eq!(booms[0].at, [1.5, 642.5, 3.5]);
}
