//! 脚步、受击和游泳音效：走联机客户端，体征由服务端状态行给出。

use super::{has, rig, Log};
use crate::sfx::Sfx;
use mw_audio::{Play, Sound, SoundTable};
use mw_play::VoxelGame;
use mw_player::{FrameInput, MoveInput};
use mw_world::{BlockRegistry, AIR};
use std::{cell::RefCell, rc::Rc};

/// 平石台上站着的联机玩家。
fn ground() -> (VoxelGame, Sfx, Rc<RefCell<Vec<Play>>>) {
    let mut g = rig::client();
    let stone = g.registry().lookup("base:stone").unwrap();
    let fill = |y| if y == 3 { stone } else { AIR };
    rig::arrive(&mut g, [8.5, 64.0, 8.5], -2..=2, 3..=4, fill);
    for _ in 0..120 {
        g.frame(&FrameInput::default(), 1. / 60.);
    }
    assert!(g.player().body.on_ground);
    let log = Rc::new(RefCell::new(Vec::new()));
    let sfx = Sfx::new(SoundTable::default(), Box::new(Log(log.clone())));
    (g, sfx, log)
}

#[test]
fn walking_makes_footsteps_and_damage_makes_hurt() {
    let (mut g, mut sfx, log) = ground();
    // 首份状态只对齐体征，不算受击。
    g.apply_remote_status("20 15000\nstandard 20");
    let walk = FrameInput {
        movement: MoveInput {
            forward: 1.0,
            ..Default::default()
        },
        ..FrameInput::default()
    };
    for _ in 0..240 {
        let out = g.frame(&walk, 1. / 60.);
        sfx.update(&g, &out, 1. / 60.);
    }
    assert!(has(&log, |s| matches!(s, Sound::Step(_))), "走路该有脚步声");

    g.apply_remote_status("17 15000\nstandard 20\nhurt 1 turret 3 0 0 0 0 0 0 0");
    let out = g.frame(&FrameInput::default(), 1. / 60.);
    sfx.update(&g, &out, 1. / 60.);
    assert!(has(&log, |s| s == Sound::Hurt));
}

#[test]
fn dying_on_the_server_makes_one_death_cue() {
    let (mut g, mut sfx, log) = ground();
    g.apply_remote_status("20 15000\nstandard 20");
    let out = g.frame(&FrameInput::default(), 1. / 60.);
    sfx.update(&g, &out, 1. / 60.);
    g.remote_death(None, mw_play::DamageSource::Command);
    for _ in 0..30 {
        let out = g.frame(&FrameInput::default(), 1. / 60.);
        sfx.update(&g, &out, 1. / 60.);
    }
    let deaths = log.borrow();
    let deaths = deaths.iter().filter(|p| p.sound == Some(Sound::Death));
    assert_eq!(deaths.count(), 1);
}

#[test]
fn standing_still_is_silent() {
    let (mut g, mut sfx, log) = ground();
    for _ in 0..240 {
        let out = g.frame(&FrameInput::default(), 1. / 60.);
        sfx.update(&g, &out, 1. / 60.);
    }
    log.borrow_mut().clear();
    for _ in 0..120 {
        let out = g.frame(&FrameInput::default(), 1. / 60.);
        sfx.update(&g, &out, 1. / 60.);
    }
    assert!(
        log.borrow().is_empty(),
        "{:?}",
        log.borrow()
            .iter()
            .map(|p| p.key.clone())
            .collect::<Vec<_>>()
    );
}

#[test]
fn swimming_plays_splash_swim_exit_and_drown_cues() {
    let (mut g, mut sfx, log) = ground();
    let out = g.frame(&FrameInput::default(), 1. / 60.);
    sfx.update(&g, &out, 1. / 60.);
    log.borrow_mut().clear();

    // 入水 + 划水。
    let mut at = g.player().body.pos;
    g.player_mut().body.in_liquid = true;
    g.player_mut().body.head_in_liquid = true;
    g.player_mut().body.head_in_lava = false;
    let mut enter_out = out;
    enter_out.fx_events.push(mw_play::FxEvent::WaterEnter {
        at: at.to_array(),
        speed: 1.0,
    });
    sfx.update(&g, &enter_out, 1. / 60.);
    assert!(has(&log, |s| s == Sound::Splash));

    at.z -= 2.5;
    g.player_mut().body.pos = at;
    enter_out.fx_events.clear();
    sfx.update(&g, &enter_out, 1. / 60.);
    assert!(has(&log, |s| s == Sound::Swim));

    // 水下缺氧受伤 -> 呛水音效。
    let mut drown_out = enter_out;
    drown_out.vitals.air_ms = 0;
    drown_out.fx_events.push(mw_play::FxEvent::Hurt {
        at: at.to_array(),
        amount: 2,
        from: None,
    });
    sfx.update(&g, &drown_out, 1. / 60.);
    assert!(has(&log, |s| s == Sound::Drown));

    // 出水 -> 出水水花声。
    g.player_mut().body.in_liquid = false;
    g.player_mut().body.head_in_liquid = false;
    drown_out.fx_events.clear();
    sfx.update(&g, &drown_out, 1. / 60.);
    assert!(has(&log, |s| s == Sound::SplashOut));
}
