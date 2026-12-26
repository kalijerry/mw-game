//! 单机玩家实际收到的灯座与灯头，断线重连沿用同一份世界。

use glam::DVec3;
use mw_net_glue::Stepper;
use mw_play::ControlledFixture;
use mw_stream::StreamConfig;
use mw_world::BlockRegistry;

fn lamps(b: &Stepper) -> Vec<(u64, DVec3, ControlledFixture)> {
    let mut found = Vec::new();
    let eye = b.game.player().body.pos;
    b.game.circuit_lamps(eye, |id, at, fixture, _| {
        found.push((id, at, fixture));
    });
    found
}

#[test]
fn circuit_controls_fixed_rotating_and_warning_lenses() -> Result<(), String> {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    mw_network::authority::create_world(&dir, 4635).unwrap();
    let view = || StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..Default::default()
    };
    let mut b = Stepper::open(&dir, view())?;
    b.level()?;
    for name in ["floodlight", "ceiling_lamp"] {
        let item = b.items.id(name).unwrap();
        let block = b.block_id(&format!("base:{name}"));
        assert_eq!(b.game.bindings().block_of(item), Some(block));
        assert!(!b.game.recipes().makers(item).is_empty());
        assert_eq!(b.game.registry().emission(block), 0);
    }
    b.set([-2, 0, -2], "base:lever")?;
    b.set([-1, 0, -2], "base:signal_wire")?;
    b.set([0, 0, -2], "base:signal_lamp")?;
    b.set([1, 0, -2], "base:floodlight")?;
    b.set([0, 1, -2], "base:floodlight")?;
    b.set([0, 0, -1], "base:ceiling_lamp")?;
    b.beats(10)?;
    assert!(lamps(&b).is_empty());

    b.aim([-1.5, 0.3, -1.5]);
    b.click()?;
    b.beats_until("拉杆带动灯组", 80, |b| lamps(b).len() == 3)?;
    let first = lamps(&b);
    let mut kinds = first.iter().map(|(_, _, lens)| lens);
    let east =
        |l: &ControlledFixture| matches!(l, ControlledFixture::Fixed(d) if d.dir() == (1, 0, 0));
    assert!(kinds.clone().any(east));
    assert!(kinds.clone().any(|l| *l == ControlledFixture::Rotating));
    assert!(kinds.any(|l| *l == ControlledFixture::Ceiling));
    for _ in 0..144 {
        assert_eq!(lamps(&b), first);
    }

    // 重连时先收到碰撞区块，等载具清单的冻结帧不能沿用上一个场景的灯。
    b.game.await_vehicles();
    assert!(b.game.remote_ready() && !b.game.landed());
    assert!(lamps(&b).is_empty());
    b.close(&dir)?;
    let mut b = Stepper::open(&dir, view())?;
    b.beats_until("重连后恢复灯组", 80, |b| lamps(b) == first)?;
    b.set([-1, 0, -2], "base:air")?;
    b.beats_until("断线熄灯", 80, |b| lamps(b).is_empty())?;
    b.set([0, 0, -2], "base:indicator_lamp")?;
    b.set([-1, 0, -2], "base:signal_wire")?;
    b.beats_until("满强度警示", 80, |b| {
        let lights = lamps(b);
        lights.len() == 2
            && lights
                .iter()
                .all(|l| l.2 == ControlledFixture::Warning { red: true })
    })?;
    b.set([0, 1, -2], "base:air")?;
    b.beats_until("拆灯", 80, |b| lamps(b).len() == 1)?;
    b.set([0, 0, -2], "base:air")?;
    b.beats_until("拆灯座", 80, |b| lamps(b).is_empty())?;
    Ok(())
}
