//! 床：放一张占两格，右键绑定重生点，夜里睡到黎明；重开后仍在床边重生，床没了回出生点。
use super::hunger::{catch_up, make_hungry};
use super::{right_click, view, world, World};
use mw_net_glue::{Stepper, Window};
use mw_play::Survival;
use mw_player::FrameInput;
use mw_ui::slot_ops::{SlotOp, KIND_CLICK};
use mw_ui::slots::Region;
use mw_world::{BlockPos, AIR};

const BED: [i32; 3] = [2, 0, 0];

/// 发一行指令，返回服务端的回话。
fn say(b: &mut Stepper, line: &str) -> String {
    let seen = b.net.replies.len();
    b.command(line.into(), |b| b.net.replies.len() > seen)
        .unwrap();
    b.net.replies[seen].1.clone()
}

/// 右键点一下床尾。
fn use_bed(b: &mut Stepper) {
    b.aim([2.5, 0.4, 0.5]);
    b.click().unwrap();
}

/// 水平方向站到了 `cell` 那一格的中心。
fn over(b: &Stepper, cell: BlockPos) -> bool {
    let p = b.game.player().body.pos;
    (p.x - (cell.x as f64 + 0.5)).abs() < 0.1 && (p.z - (cell.z as f64 + 0.5)).abs() < 0.1
}

/// 死一次再按重生，等人回到 `cell` 上方。
fn die_and_respawn(b: &mut Stepper, cell: BlockPos) {
    b.command("/kill".into(), |b| b.net.died.is_some()).unwrap();
    b.net.died = None;
    assert!(b.game.request_remote_respawn());
    b.until("重生到位", |b| {
        over(b, cell) && !b.game.vitals_view().dead
    })
    .unwrap();
}

#[test]
fn right_click_binds_by_day_and_sleeps_to_dawn_at_night() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.set(BED, "base:bed").unwrap();
    let bed = b.at(BED[0], BED[1], BED[2]);
    say(b, "/time set 12");
    use_bed(b);
    assert_eq!(say(b, "/time query"), "time is 12.00h", "白天只绑定");
    die_and_respawn(b, bed);
    let y = b.game.player().body.pos.y - bed.y as f64;
    assert!((0.5..=1.01).contains(&y), "站在床上：{y}");

    // 重生后人就在床上，挪回原处再点一次。
    let home = b.at(0, 0, 0);
    let line = format!(
        "/tp {} {} {}",
        home.x as f64 + 0.5,
        home.y,
        home.z as f64 + 0.5
    );
    b.command(line, |b| over(b, home)).unwrap();
    say(b, "/time set 23");
    use_bed(b);
    assert_eq!(say(b, "/time query"), "time is 6.00h", "夜里睡到黎明");
}

/// 熔炉烧一段，中途睡或不睡，返回熔炉内容。
fn furnace_after(sleep: bool) -> Vec<u8> {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.set(BED, "base:bed").unwrap();
    b.set([-2, 0, 0], "base:furnace").unwrap();
    let at = b.at(-2, 0, 0);
    for (key, cell) in [("iron_ore", 0), ("coal", 2)] {
        b.hold(key, 2).unwrap();
        let item = b.items.id(key).unwrap();
        let from = (0..9)
            .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == item))
            .expect(key);
        let click = |region, slot| SlotOp {
            region,
            kind: KIND_CLICK,
            slot,
            slot2: 0,
            button: 0,
            count: 0,
        };
        let ops = [
            click(Region::Player, from as u16),
            click(Region::Machine, cell),
        ];
        b.slots(Window::Furnace([at.x, at.y, at.z]), &ops).unwrap();
        b.until("进了熔炉", |b| b.count(key) == 0).unwrap();
    }
    say(b, "/time set 23");
    b.beats(10).unwrap();
    if sleep {
        use_bed(b);
        assert_eq!(say(b, "/time query"), "time is 6.00h");
    }
    b.beats(10).unwrap();
    b.chest(at).unwrap().expect("熔炉有内容")
}

#[test]
fn sleeping_does_not_advance_the_industry_clock() {
    assert_eq!(furnace_after(true), furnace_after(false));
}

#[test]
fn the_bound_bed_survives_reopen_and_falls_back_when_broken() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    let (home, bed) = (b.at(0, 0, 0), b.at(BED[0], BED[1], BED[2]));
    b.set(BED, "base:bed").unwrap();
    say(&mut b, "/time set 12");
    use_bed(&mut b);
    make_hungry(&mut b);
    b.close(&dir).unwrap();

    let mut b = Stepper::open(&dir, view()).unwrap();
    b.until("饿着回来", |b| {
        b.game.hunger_view().bar < b.game.hunger_view().max
    })
    .unwrap();
    die_and_respawn(&mut b, bed);
    b.until("重生补满饱腹", |b| {
        b.game.hunger_view().bar == b.game.hunger_view().max
    })
    .unwrap();

    b.set(BED, "base:air").unwrap();
    die_and_respawn(&mut b, home);
}

#[test]
#[ignore = "联机重生回退到出生点时不提示床没了，旧单机会提示（#3351）"]
fn respawning_without_the_bed_says_so() {
    let mut w = world(2026);
    let b = &mut w.bench;
    let home = b.at(0, 0, 0);
    b.set(BED, "base:bed").unwrap();
    use_bed(b);
    b.set(BED, "base:air").unwrap();
    b.command("/kill".into(), |b| b.net.died.is_some()).unwrap();
    assert!(b.game.request_remote_respawn());
    let mut notes = Vec::new();
    for _ in 0..500 {
        b.net.receive(&mut b.game, &b.items, &mut b.inv);
        let mut survival = Survival {
            inv: &mut b.inv,
            items: &b.items,
            mode: b.mode,
        };
        let out = b
            .game
            .frame_with(&FrameInput::default(), 0.05, &mut survival);
        notes.extend(out.notices);
        b.net.send(&mut b.game, 0.05);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(over(b, home));
    assert!(
        notes.iter().any(|n| n.contains("床铺已损坏或移除")),
        "{notes:?}"
    );
}

#[test]
fn a_bed_takes_two_cells_and_breaking_the_head_returns_one() {
    let mut w = world(2026);
    let b = &mut w.bench;
    // 床头落在铺好的石台外一格。
    b.set([0, -1, -3], "base:stone").unwrap();
    b.set([0, 0, -3], "base:air").unwrap();
    b.hold("bed", 1).unwrap();
    b.aim([0.5, 0.0, -1.5]);
    let (foot, head) = (b.at(0, 0, -2), b.at(0, 0, -3));
    right_click(b, foot);
    b.sync(head).unwrap();
    assert_eq!(b.game.block(foot), Some(b.block_id("base:bed:south")));
    assert_eq!(b.game.block(head), Some(b.block_id("base:bed_head:south")));
    b.until("扣掉一张", |b| b.count("bed") == 0).unwrap();

    b.aim([0.5, 0.55, -2.7]);
    b.dig([0, 0, -3]).unwrap();
    b.beats(30).unwrap();
    b.sync(foot).unwrap();
    catch_up(b);
    assert_eq!(b.game.block(foot), Some(AIR));
    assert_eq!(b.game.block(head), Some(AIR));
    assert!(b.count("bed") <= 1, "只掉一张床");
}
