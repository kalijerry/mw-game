//! 右键照料牲畜：挤奶、剪毛、喂食繁殖，都从准星瞄准和按下右键开始。
use super::motion::{catch_up, summon};
use crate::world;
use mw_net_glue::Stepper;
use mw_player::FrameInput;
use mw_world::Coord;

const DAIRY: &str = "base:animal_dairy";
const FLEECE: &str = "base:animal_fleece";

/// 切到快捷栏里拿着 `key` 的那格。
fn select(b: &mut Stepper, key: &str) {
    let item = b.items.id(key).expect(key);
    let slot = (0..9)
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == item))
        .expect("在快捷栏里");
    b.frame(FrameInput {
        slot_key: Some(slot),
        ..Default::default()
    });
    b.settle().unwrap();
}

/// 准星对着编号为 `id` 的生物身体中部。
fn aim_actor(b: &mut Stepper, id: u64) {
    catch_up(b);
    let pos = b.game.actor_record(id).expect("生物还在").pose.pos_mm;
    let origin = b.at(0, 0, 0);
    let rel = |mm: Coord, from: Coord| ((mm - from * 1_000) as f64 / 1_000.0) as f32;
    b.aim([
        rel(pos[0], origin.x),
        rel(pos[1], origin.y) + 0.5,
        rel(pos[2], origin.z),
    ]);
}

/// 统计当前客户端可见的某类生物数量。
fn count_kind(b: &Stepper, kind: &str) -> usize {
    b.game
        .actor_instances(1.0)
        .iter()
        .filter(|a| a.kind_name == kind)
        .count()
}

/// 瞄准生物按一次右键，返回服务端是否接受这次操作。
fn tend_click(b: &mut Stepper, id: u64) -> Result<(), String> {
    aim_actor(b, id);
    b.net.outcomes.clear();
    b.click().unwrap();
    assert!(!b.net.outcomes.is_empty(), "应该发出照料命令");
    b.net.outcomes.values().next().unwrap().clone()
}

#[test]
fn clicking_a_dairy_cow_with_a_bucket_gives_milk_and_keeps_the_bucket() {
    let mut w = world(2026);
    let b = &mut w.bench;
    let (cow, _) = summon(b, DAIRY, [2, 0, 0]);
    b.hold("bucket", 1).unwrap();

    tend_click(b, cow).unwrap();
    b.until("拿到奶", |b| b.count("milk") == 1).unwrap();
    assert_eq!(b.count("bucket"), 1, "桶不消耗");

    let again = tend_click(b, cow);
    assert!(again.is_err(), "挤奶冷却内不应再出奶：{again:?}");
    assert_eq!(b.count("milk"), 1);
}

#[test]
fn clicking_a_fleece_sheep_with_shears_gives_fleece_and_keeps_the_shears() {
    let mut w = world(2026);
    let b = &mut w.bench;
    let (sheep, _) = summon(b, FLEECE, [2, 0, 0]);
    b.hold("shears", 1).unwrap();

    tend_click(b, sheep).unwrap();
    b.until("拿到绒毛", |b| b.count("fleece") == 2).unwrap();
    assert_eq!(b.count("shears"), 1, "剪刀不消耗");

    let again = tend_click(b, sheep);
    assert!(again.is_err(), "剪毛冷却内不应再出绒毛：{again:?}");
    assert_eq!(b.count("fleece"), 2);
}

#[test]
fn clicking_two_dairy_cows_with_fodder_breeds_a_juvenile_that_takes_fodder_not_a_bucket() {
    let mut w = world(2026);
    let b = &mut w.bench;
    let (first, _) = summon(b, DAIRY, [2, 0, -2]);
    let (second, _) = summon(b, DAIRY, [2, 0, 2]);
    b.hold("fodder", 4).unwrap();
    b.hold("bucket", 1).unwrap();

    select(b, "fodder");
    tend_click(b, first).unwrap();
    b.until("扣一份饲料", |b| b.count("fodder") == 3).unwrap();
    assert!(tend_click(b, first).is_err(), "已在繁殖意愿中");
    assert_eq!(b.count("fodder"), 3);

    tend_click(b, second).unwrap();
    b.until("再扣一份饲料", |b| b.count("fodder") == 2).unwrap();
    b.beats_until("出生幼体", 40, |b| {
        catch_up(b);
        count_kind(b, DAIRY) == 3
    })
    .unwrap();

    let baby = b
        .game
        .actor_instances(1.0)
        .into_iter()
        .find(|a| a.kind_name == DAIRY && a.id != first && a.id != second)
        .expect("幼体在场")
        .id;

    select(b, "bucket");
    let milk_res = tend_click(b, baby);
    b.settle().unwrap();
    assert!(
        milk_res.is_err(),
        "幼体不能挤奶：{milk_res:?}，牛奶={}",
        b.count("milk")
    );
    assert_eq!(b.count("milk"), 0);

    select(b, "fodder");
    tend_click(b, baby).unwrap();
    b.until("喂幼体扣一份饲料", |b| b.count("fodder") == 1)
        .unwrap();
}
