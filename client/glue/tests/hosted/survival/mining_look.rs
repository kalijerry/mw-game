//! 准星对着不同东西时出哪张卡：生物、水与熔岩、方块，以及什么都没对着。
use super::mining_pick::frame_out;
use crate::{world, World};
use mw_net_glue::Stepper;
use mw_play::WANDERER_KIND;

/// 站在石台上朝正东平视，眼前清空到够不着为止。
fn open() -> World {
    let mut w = world(7);
    let b = &mut w.bench;
    for x in 3..=8 {
        b.set([x, 1, 0], "base:air").unwrap();
    }
    b.aim([8.0, 1.62, 0.5]);
    w
}

/// 走一帧后问准星对着什么，返回卡上的各行。
fn card(b: &mut Stepper) -> Option<Vec<String>> {
    let out = frame_out(b);
    b.game.look_aimed(out.target, false, None).map(|c| c.lines)
}

#[test]
fn nothing_in_front_means_no_card_and_a_block_has_one() {
    let mut w = open();
    let b = &mut w.bench;
    assert_eq!(card(b), None);
    b.set([3, 1, 0], "base:planks").unwrap();
    assert_eq!(card(b).unwrap()[0], "木板");
}

#[test]
fn water_and_lava_have_cards_but_not_while_inside_them() {
    let mut w = open();
    let b = &mut w.bench;
    b.set([4, 1, 0], "base:planks").unwrap();
    for (name, title) in [("base:water", "水"), ("base:lava", "熔岩")] {
        b.set([2, 1, 0], name).unwrap();
        let lines = card(b).unwrap();
        assert_eq!(lines[0], title);
        assert_eq!(lines[1], format!("{name} · 来源 base"));
    }
    // 眼睛泡在水里：照样看得到对面的方块。
    b.set([2, 1, 0], "base:water").unwrap();
    b.set([0, 1, 0], "base:water").unwrap();
    b.aim([8.0, 1.62, 0.5]);
    assert_eq!(card(b).unwrap()[0], "木板");
}

#[test]
fn a_creature_in_front_of_a_block_wins() {
    let mut w = open();
    let b = &mut w.bench;
    b.set([3, 0, 0], "base:planks").unwrap();
    b.aim([2.5, 0.5, 0.5]);
    assert_eq!(card(b).unwrap()[0], "木板");
    let o = b.at(0, 0, 0);
    let line = format!(
        "/summon {WANDERER_KIND} {} {} {} persistent",
        o.x as f64 + 2.5,
        o.y,
        o.z as f64 + 0.5
    );
    b.net.replies.clear();
    b.command(line, |b| !b.net.replies.is_empty()).unwrap();
    assert!(b.net.replies[0].0, "{}", b.net.replies[0].1);
    // 走一拍让它进画面就停住世界：多走几拍它自己会走出准星。
    b.beats(1).unwrap();
    b.until("看到生物", |b| {
        card(b).is_some_and(|lines| lines[0] == "游荡生物")
    })
    .unwrap();
    let lines = card(b).unwrap();
    assert_eq!(lines[0], "游荡生物");
    assert_eq!(lines[1], format!("{WANDERER_KIND} · 来源 base"));
}
