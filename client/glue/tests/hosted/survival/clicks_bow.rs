//! 弓：按住右键拉弦、松开射出，只靠玩家输入；扣箭、磨损和敌怪掉血看服务端发回的结果。
use crate::world;
use mw_net_glue::Stepper;
use mw_play::i18n::tr;
use mw_player::FrameInput;
use mw_world::Coord;
use std::time::{Duration, Instant};

pub(super) const ARROW: &str = "arrow_flint";
const MOB: &str = "base:mob_wanderer";

/// 按住右键 `n` 帧（第一帧是按下）。世界不推进。
pub(super) fn hold_use(b: &mut Stepper, n: usize) {
    for i in 0..n {
        b.frame(FrameInput {
            use_pressed: i == 0,
            use_held: true,
            ..Default::default()
        });
    }
}

/// 松开右键走一帧，等回话；发出去的命令服务端都得认。
pub(super) fn release(b: &mut Stepper) {
    b.net.outcomes.clear();
    b.frame(FrameInput::default());
    b.settle().unwrap();
    assert!(
        b.net.outcomes.values().all(Result::is_ok),
        "服务端拒绝：{:?}",
        b.net.outcomes
    );
}

/// 拉满弓射一箭。
fn shoot_bow(b: &mut Stepper) {
    hold_use(b, 24);
    release(b);
}

/// 只走帧，让客户端收齐服务端此刻的生物和掉落。
pub(super) fn catch_up(b: &mut Stepper) {
    let until = Instant::now() + Duration::from_millis(600);
    while Instant::now() < until {
        b.frame(FrameInput::default());
    }
}

/// 脚前两格召一只常驻敌怪，返回编号。
pub(super) fn summon_mob(b: &mut Stepper) -> u64 {
    let at = b.at(2, 0, 0);
    let (x, z) = (at.x as f64 + 0.5, at.z as f64 + 0.5);
    let line = format!("/summon {MOB} {x} {} {z} persistent", at.y);
    let seen = b.net.replies.len();
    b.command(line, |b| b.net.replies.len() > seen).unwrap();
    let (ok, message) = &b.net.replies[seen];
    assert!(ok, "{message}");
    let id = message.strip_prefix("summoned ").expect("回执带编号");
    let id = id.parse().unwrap();
    b.beats_until("召唤的敌怪出现", 40, |b| {
        b.game.actor_record(id).is_some()
    })
    .unwrap();
    id
}

/// 准星对准敌怪此刻的胸口。
pub(super) fn aim_at(b: &mut Stepper, id: u64) {
    catch_up(b);
    let pos = b.game.actor_record(id).expect("敌怪还在").pose.pos_mm;
    let origin = b.at(0, 0, 0);
    let rel = |mm: Coord, from: Coord| ((mm - from * 1_000) as f64 / 1_000.0) as f32;
    b.aim([
        rel(pos[0], origin.x),
        rel(pos[1], origin.y) + 0.9,
        rel(pos[2], origin.z),
    ]);
}

/// 地上和背包里的骨头总数。
pub(super) fn bones(b: &Stepper) -> u32 {
    let id = b.items.id("bone").expect("bone").0;
    let ground = b.game.loose_items().filter(|d| d.item == id);
    ground.map(|d| d.count).sum::<u32>() + b.count("bone")
}

/// 手里那件还能用几次、满耐久几次。
pub(super) fn durability(b: &Stepper) -> (u32, u32) {
    let held = b.inv.held().expect("手里有东西");
    let (left, max) = b.items.tool_durability(held).expect("会磨损");
    (left, max)
}

#[test]
fn a_drawn_bow_shoots_on_release_and_takes_one_arrow_and_one_use() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.hold(ARROW, 5).unwrap();
    b.hold("bow", 1).unwrap();
    let (full, max) = durability(b);
    assert_eq!(full, max);
    b.aim([8.0, 1.62, 0.5]);
    hold_use(b, 24);
    // 继续按住走帧：settle 和 beats 走的是空输入，等于松手，这里不能用。
    for _ in 0..40 {
        b.net.tick().unwrap();
        b.frame(FrameInput {
            use_held: true,
            ..Default::default()
        });
    }
    assert_eq!(b.count(ARROW), 5, "还按着不该出手");
    release(b);
    b.until("扣一支箭", |b| b.count(ARROW) == 4).unwrap();
    b.beats(10).unwrap();
    assert_eq!(b.count(ARROW), 4, "只扣一支");
    assert_eq!(durability(b), (max - 1, max), "弓磨损一次");
}

#[test]
fn full_draw_flint_arrows_wear_a_mob_down_and_the_third_kills_it() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.hold(ARROW, 5).unwrap();
    b.hold("bow", 1).unwrap();
    let mob = summon_mob(b);
    // 生命 10，拉满的燧石箭每支 4：两支不死，第三支倒下。
    for shot in 1..=3 {
        assert_eq!(bones(b), 0, "第 {shot} 箭之前还没倒");
        aim_at(b, mob);
        shoot_bow(b);
        b.until("扣箭", |b| b.count(ARROW) == 5 - shot).unwrap();
        b.beats(10).unwrap();
        catch_up(b);
        if shot < 3 {
            assert!(b.game.actor_record(mob).is_some(), "第 {shot} 箭不该打死");
        }
    }
    b.beats_until("第三箭打死", 40, |b| {
        b.game.actor_record(mob).is_none() && bones(b) > 0
    })
    .unwrap();
    assert_eq!(bones(b), 1, "普通敌怪掉一根骨头");
}

#[test]
fn a_bow_without_arrows_only_says_so() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.hold("bow", 1).unwrap();
    let (_, max) = durability(b);
    b.notices.clear();
    hold_use(b, 24);
    release(b);
    b.beats(10).unwrap();
    assert!(
        b.notices.contains(&tr("play.combat.no_arrows")),
        "{:?}",
        b.notices
    );
    assert_eq!(durability(b), (max, max), "没射出去不磨损");
}

#[test]
fn creative_shoots_without_arrows_and_a_short_click_is_not_sent() {
    let mut w = world(2026);
    let b = &mut w.bench;
    let seen = b.net.replies.len();
    b.command("/gamemode creative".into(), |b| b.net.replies.len() > seen)
        .unwrap();
    b.hold("bow", 1).unwrap();
    // 这套测试台的模式不随服务端走，手动对齐。
    b.mode = mw_play::Mode::Creative;
    // 按一下就松：没拉够，只提示，不发命令。
    b.notices.clear();
    b.net.outcomes.clear();
    hold_use(b, 3);
    release(b);
    b.beats(5).unwrap();
    assert!(b.net.outcomes.is_empty(), "{:?}", b.net.outcomes);
    assert!(
        b.notices.contains(&tr("play.combat.bow_short")),
        "{:?}",
        b.notices
    );
    // 拉满：没有箭也射得出去。
    let eye = b.game.player().body.eye();
    let aim = b.game.player().look.direction();
    hold_use(b, 24);
    release(b);
    b.beats_until("箭出手", 40, |b| flying(b).is_some())
        .unwrap();
    // 出手方向就是准星方向：水平方位一致，高度只会因重力往下掉。
    let at = glam::DVec3::from(flying(b).unwrap()) - eye;
    let aim = aim.as_dvec3();
    let flat = |v: glam::DVec3| glam::DVec2::new(v.x, v.z).normalize();
    assert!(flat(at).angle_to(flat(aim)).abs() < 0.01, "{at} {aim}");
    let straight = aim * (at.dot(aim));
    assert!(at.y <= straight.y + 0.15, "{at} {straight}");
}

/// 正在飞或插着的箭的位置。
fn flying(b: &Stepper) -> Option<[f64; 3]> {
    let all = b.game.actor_instances(1.);
    let arrow = all.iter().find(|a| a.kind_name == "base:shot_arrow");
    arrow.map(|a| a.pos.map(f64::from))
}
