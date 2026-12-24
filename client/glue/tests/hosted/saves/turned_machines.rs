//! 有立体造型的机器朝哪边放，客户端都认得：区块装得上，重开存档后还在。
use crate::{right_click, view, world, World};
use mw_net_glue::Stepper;
use mw_world::BlockRegistry;

#[test]
fn turned_machines_load_and_survive_reopen() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(11);
    let machines = [
        "spinner",
        "loom",
        "drying_rack",
        "sawmill_t1",
        "centrifuge_t1",
        "mixer_t1",
    ];
    // 都在东边：朝东看着放，机器正面朝西，不是默认的朝北。
    let cells = [(3, -2), (3, -1), (3, 0), (3, 1), (3, 2), (2, 0)];
    let placed: Vec<_> = cells
        .into_iter()
        .zip(machines)
        .map(|((x, z), key)| {
            let at = b.at(x, 0, z);
            b.hold(key, 1).unwrap();
            let eye = b.game.player().body.pos + glam::DVec3::Y * 1.62;
            let floor = glam::DVec3::new(at.x as f64 + 0.5, at.y as f64, at.z as f64 + 0.5);
            let d = (floor - eye).as_vec3().normalize();
            let look = &mut b.game.player_mut().look;
            look.yaw = d.x.atan2(-d.z);
            look.pitch = d.y.asin();
            right_click(&mut b, at);
            let id = b.game.block(at).expect("区块装得上");
            let name = &b.game.registry().def(id).expect("认得的方块").name;
            assert!(name.starts_with(&format!("base:{key}:")), "{key}: {name}");
            (at, id)
        })
        .collect();
    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    for (at, id) in placed {
        b.until("区块", |b| b.game.block(at).is_some()).unwrap();
        assert_eq!(b.game.block(at), Some(id));
    }
}
