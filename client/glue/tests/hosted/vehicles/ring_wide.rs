//! 三格宽的整机在大环上放得下、拿得起。
use super::clicks_ring::{stay, step};
use super::ring_cargo::{aboard, hold, look_down};
use crate::World;
use mw_net_glue::Stepper;
use mw_network::authority::Scene;
use mw_player::FrameInput;
use mw_world::{BlockPos, Coord, AIR};

const COAL: u32 = 12;

/// 脚边立在环面上的方块。
fn standing(b: &Stepper) -> Vec<BlockPos> {
    let (key, feet) = b.game.on_space().expect("站在环上");
    let [u, s] = [feet.x, feet.z].map(|v| v.floor() as Coord);
    let near = (-5..=5).flat_map(|x| (0..5).flat_map(move |h| (-6..=2).map(move |z| (x, h, z))));
    near.map(|(x, h, z)| BlockPos::new(u + x, h, s + z))
        .filter(|p| b.game.space_block(key, *p) != Some(AIR))
        .collect()
}

/// 落脚的地方不固定，可能挨着环上的屋子和树。先清出一块空地。
fn clear(b: &mut Stepper) {
    let key = b.game.on_space().unwrap().0;
    let cells = standing(b);
    b.net
        .stage(move |s: &mut Scene<'_>| {
            for p in cells {
                s.put_on_ring(key.0, [p.x, p.y, p.z], "air").unwrap();
            }
        })
        .unwrap();
    let bare = (0..60).any(|_| {
        stay(b, 1);
        standing(b).is_empty()
    });
    assert!(bare, "没清干净：{:?}", standing(b));
}

fn click(b: &mut Stepper) {
    let press = FrameInput {
        use_pressed: true,
        use_held: true,
        ..Default::default()
    };
    step(b, press);
    stay(b, 15);
}

/// 放在身前，贴着再放一台放不下，挖一格整台到手，里面的料也还来。
#[test]
fn a_wide_machine_goes_down_whole_and_comes_up_whole() {
    let World {
        bench: mut b, _tmp, ..
    } = aboard();
    b.net.server_command("/gamemode survival".into());
    b.mode = mw_play::Mode::Survival;
    b.hold("crusher_t3", 2).unwrap();
    clear(&mut b);
    look_down(&mut b, -0.35);
    click(&mut b);
    let body = standing(&b);
    assert_eq!(body.len(), 18, "整台都放下了：{:?}", b.net.told);
    assert_eq!(b.count("crusher_t3"), 1);

    look_down(&mut b, -0.5);
    click(&mut b);
    assert_eq!(standing(&b), body, "放不下时一格也不动");
    assert_eq!(b.count("crusher_t3"), 1);

    // 机身中间有空隙，压低准星对着实心的下半截。
    look_down(&mut b, -0.3);
    let out = super::ring_works::click(&mut b);
    let at = out.opened.expect("点机身能打开");
    b.net
        .stage(move |s: &mut Scene<'_>| s.feed([at.x, at.y, at.z], "coal", COAL).unwrap())
        .unwrap();
    let gone = (0..400).any(|_| {
        step(&mut b, hold());
        standing(&b).is_empty()
    });
    assert!(gone, "还留着：{:?}", standing(&b));
    stay(&mut b, 20);
    // 挖出来的落在环面上，走过去才捡得起；背包里和地上的合起来一样不少。
    let all = ["crusher_t3", "coal"].map(|k| {
        let id = b.items.id(k).unwrap().0;
        let lying = b.game.loose_items().filter(|d| d.item == id);
        b.count(k) + lying.map(|d| d.count).sum::<u32>()
    });
    assert_eq!(all, [2, COAL]);
}
