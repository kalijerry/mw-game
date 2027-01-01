//! 流浪商人和饰毯驮兽：右键用召唤卵放出来，准星信息卡带图标，掉进水里浮着。
use super::motion::{catch_up, pose, summon};
use crate::world;
use mw_net_glue::Stepper;
use mw_world::Coord;

const CARAVAN: [(&str, &str); 2] = [
    ("base:wandering_trader", "spawn_egg_wandering_trader"),
    ("base:pack_beast", "spawn_egg_pack_beast"),
];

fn first(b: &Stepper, kind: &str) -> Option<u64> {
    let all = b.game.actor_instances(1.0);
    all.iter().find(|a| a.kind_name == kind).map(|a| a.id)
}

#[test]
fn right_clicking_the_egg_brings_one_out_and_the_card_shows_its_icon() {
    for (kind, egg) in CARAVAN {
        let mut w = world(2026);
        let b = &mut w.bench;
        for x in 2..=4 {
            b.set([x, -1, 0], "base:stone").unwrap();
            for y in 0..=2 {
                b.set([x, y, 0], "base:air").unwrap();
            }
        }
        b.hold(egg, 1).unwrap();
        b.aim([3.5, -0.05, 0.5]);
        b.click().unwrap();
        b.until("生物出现", |b| first(b, kind).is_some()).unwrap();
        let id = first(b, kind).unwrap();
        catch_up(b);
        let (at, _) = pose(b, id);
        let origin = b.at(0, 0, 0);
        let rel = |mm: Coord, from: Coord| ((mm - from * 1_000) as f64 / 1_000.0) as f32;
        b.aim([
            rel(at[0], origin.x),
            rel(at[1], origin.y) + 0.8,
            rel(at[2], origin.z),
        ]);
        let card = b.game.look_aimed(None, false, None).expect("有信息卡");
        assert!(card.lines[1].contains(kind), "{:?}", card.lines);
        assert_eq!(card.icon, b.items.id(egg).map(|i| i.0), "{kind}");
    }
}

#[test]
fn the_caravan_floats_instead_of_sinking() {
    let mut w = world(2026);
    let b = &mut w.bench;
    for x in 2..=8 {
        for z in -2..=2 {
            b.set([x, -4, z], "base:stone").unwrap();
            for y in -3..=-1 {
                let edge = x == 2 || x == 8 || z == -2 || z == 2;
                let block = if edge { "base:stone" } else { "base:water" };
                b.set([x, y, z], block).unwrap();
            }
        }
    }
    let surface = b.at(0, 0, 0).y * 1_000;
    for (n, (kind, _)) in CARAVAN.into_iter().enumerate() {
        let (id, _) = summon(b, kind, [3 + 3 * n as i32, 1, 0]);
        b.beats(60).unwrap();
        catch_up(b);
        let y = pose(b, id).0[1] - surface;
        assert!((-800..=-400).contains(&y), "{kind} 浮在水面下 {y}");
    }
}
