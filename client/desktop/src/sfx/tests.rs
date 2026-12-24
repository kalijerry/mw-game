use super::Sfx;
use mw_audio::{Backend, Play, Sound, SoundTable};
use mw_net_glue::Stepper;
use mw_network::authority::{create_world_with, NewWorldSpec};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::BlockPos;
use std::{cell::RefCell, rc::Rc};

mod online;
pub(super) mod rig;

struct Log(Rc<RefCell<Vec<Play>>>);

impl Backend for Log {
    fn play(&mut self, p: &Play) {
        self.0.borrow_mut().push(p.clone());
    }
}

fn has(log: &Rc<RefCell<Vec<Play>>>, f: impl Fn(Sound) -> bool) -> bool {
    log.borrow().iter().filter_map(|p| p.sound).any(f)
}

#[test]
fn open_without_a_sound_card_or_pack_still_works() {
    // 测试机没有声卡：接不上就退回不出声，不能 panic。
    std::env::set_var("MW_MUTE", "1");
    let mut sfx = Sfx::open(None);
    sfx.mixer.tick(100);
    let pack = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/default");
    let sfx = Sfx::open(Some(pack));
    assert!(
        sfx.mixer_has_sound("step.stone"),
        "默认包的 sounds.txt 能读到"
    );
}

/// 在超平坦世界里放下一辆现成的卡车。
fn parked_truck(b: &mut Stepper) {
    b.beats(20).unwrap();
    b.hold("vehicle_kit_truck", 1).unwrap();
    b.aim([0.5, 1.0, -2.5]);
    b.click().unwrap();
    b.until("放下了", |b| !b.game.vehicles().is_empty())
        .unwrap();
    b.beats(60).unwrap();
}

#[test]
fn breaking_vehicle_block_plays_wood_dig_and_break_at_world_pos() {
    use mw_audio::Surface;
    let dir = tempfile::tempdir().unwrap();
    let spec = NewWorldSpec {
        preset: "flat".into(),
        ..NewWorldSpec::new(2026)
    };
    create_world_with(dir.path(), &spec).unwrap();
    let cfg = StreamConfig {
        radius_h: 3,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut b = Stepper::open(dir.path(), cfg).unwrap();
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut sfx = Sfx::new(SoundTable::default(), Box::new(Log(log.clone())));
    let dt = 1.0 / 60.0;
    let idle = FrameInput::default();
    parked_truck(&mut b);
    let key = b.game.vehicles()[0];
    b.hold("log", 4).unwrap();

    let pose = b.game.vehicle_pose(key).unwrap();
    let world_of = |p: [f64; 3]| glam::DVec3::from_array(pose.point_out(p));
    // 取最外侧的一块木板，人才站得到车外。
    let planks = b.block_id("base:planks");
    // 取车斗外侧的一块木板（挡在轮子之间的那一段），人站在车外对着它。
    let target = [2, 0, 4];
    let cell = BlockPos::new(2, 0, 4);
    assert_eq!(b.game.space_block(key, cell), Some(planks), "车侧应是木板");
    let beside = world_of([5.0, 0.0, 4.5]);
    let floor = b.at(0, 0, 0).y;
    let (x, z) = (beside.x.floor(), beside.z.floor());
    b.command(format!("/tp {x} {floor} {z}"), |b| {
        (b.game.player().body.pos.x - x).abs() < 1.0
    })
    .unwrap();
    b.beats(10).unwrap();
    let center = world_of([
        target[0] as f64 + 0.5,
        target[1] as f64 + 0.5,
        target[2] as f64 + 0.5,
    ]);
    let way = (center - b.game.player().camera().eye)
        .normalize()
        .as_vec3();
    b.game.player_mut().look.yaw = way.x.atan2(-way.z);
    b.game.player_mut().look.pitch = way.y.asin();
    b.frame(idle);
    log.borrow_mut().clear();

    // 放置阶段：手持原木放在载具旁边，应发出带三维坐标的 Place(Wood)。
    let place = FrameInput {
        use_pressed: true,
        use_held: true,
        ..idle
    };
    let out = b.frame_out(place);
    sfx.update(&b.game, &out, dt);
    let place_play = log
        .borrow()
        .iter()
        .find(|p| p.sound == Some(Sound::Place(Surface::Wood)))
        .cloned()
        .expect("在载具上放置木头应播放木质放置音效");
    let place_at = place_play.at.expect("放置音效须带三维声源位置");
    assert!(
        (glam::DVec3::from_array(place_at) - center).length() < 1.8,
        "放置声源应位于载具方块主世界位置附近: at={place_at:?}, center={center:?}"
    );
    b.settle().unwrap();
    b.beats(5).unwrap();
    log.borrow_mut().clear();

    // 挖掘阶段：应触发 Wood 的 Dig 音效。
    let dig = FrameInput {
        attack_held: true,
        ..idle
    };
    for _ in 0..4 {
        let out = b.frame_out(dig);
        sfx.update(&b.game, &out, dt);
    }
    assert!(
        has(&log, |s| s == Sound::Dig(Surface::Wood)),
        "挖掘载具木板应播放木质挖掘音效"
    );

    // 创造瞬破（重置为默认材质 Stone 的新 Sfx，证明直接由 SpaceBlockCue 解析出 Wood）。
    b.mode = mw_play::Mode::Creative;
    b.frame(idle);
    let mut sfx = Sfx::new(SoundTable::default(), Box::new(Log(log.clone())));
    log.borrow_mut().clear();
    let instant = FrameInput {
        attack_held: true,
        creative_break: true,
        ..idle
    };
    let out = b.frame_out(instant);
    sfx.update(&b.game, &out, dt);
    let break_play = log
        .borrow()
        .iter()
        .find(|p| p.sound == Some(Sound::Break(Surface::Wood)))
        .cloned()
        .expect("瞬破载具木板应播放木质破坏音效");
    let at = break_play.at.expect("破坏音效须带三维声源位置");
    assert!(
        (glam::DVec3::from_array(at) - center).length() < 1.8,
        "声源应位于载具方块主世界位置附近: at={at:?}, center={center:?}"
    );
}
