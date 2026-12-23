//! 全景声桌面接线测试：六方向封闭度、设置同步、俯仰角传递与混响响应。

use super::{surroundings, Sfx};
use mw_audio::{Backend, Play, Sound, SoundTable, SpatialMode, Surface};
use mw_play::{FxEvent, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_ui::settings::audio::SpatialAudioMode;
use mw_world::{BlockPos, BlockRegistry, Coord};
use std::{cell::RefCell, f32::consts::FRAC_PI_4, rc::Rc};

struct Log(Rc<RefCell<Vec<Play>>>);

impl Backend for Log {
    fn play(&mut self, p: &Play) {
        self.0.borrow_mut().push(p.clone());
    }
}

fn rig() -> (VoxelGame, Sfx, Rc<RefCell<Vec<Play>>>) {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let log = Rc::new(RefCell::new(Vec::new()));
    let sfx = Sfx::new(SoundTable::default(), Box::new(Log(log.clone())));
    (VoxelGame::new(11, cfg).unwrap(), sfx, log)
}

fn emit_splash_at(
    game: &VoxelGame,
    sfx: &mut Sfx,
    log: &Rc<RefCell<Vec<Play>>>,
    out: &mut mw_play::FrameOutput,
    pitch: f32,
    at: [f64; 3],
) -> Play {
    sfx.mixer.tick(1000);
    log.borrow_mut().clear();
    out.camera.yaw = 0.0;
    out.camera.pitch = pitch;
    out.fx_events.clear();
    out.fx_events.push(FxEvent::WaterEnter { at, speed: 1.0 });
    sfx.update(game, out, 1.0 / 60.0);
    log.borrow()
        .iter()
        .find(|p| p.sound == Some(Sound::Splash))
        .cloned()
        .expect("应通过 Sfx::update 发出带位置的水花音效")
}

#[test]
fn enclosure_distinguishes_open_sky_floor_roof_room_and_non_solid() {
    let eye = [0.5, 1.5, 0.5];
    assert_eq!(surroundings::enclosure(eye, |_| None), 0.0);
    assert_eq!(
        surroundings::enclosure(eye, |_| Some(Surface::Grass)),
        0.0,
        "草不计入封闭度"
    );
    assert_eq!(
        surroundings::enclosure(eye, |_| Some(Surface::Water)),
        0.0,
        "水不计入封闭度"
    );
    assert_eq!(
        surroundings::enclosure([f64::NAN, 0.0, 0.0], |_| Some(Surface::Stone)),
        0.0,
        "非法坐标回退为零"
    );

    let floor_only = surroundings::enclosure(eye, |p| (p.y == 0).then_some(Surface::Stone));
    let roof_and_floor =
        surroundings::enclosure(eye, |p| (p.y == 0 || p.y == 4).then_some(Surface::Stone));
    let tight_room = surroundings::enclosure(eye, |p| {
        let near = p.x.abs() <= 1 && (0..=2).contains(&p.y) && p.z.abs() <= 1;
        (!near).then_some(Surface::Stone)
    });
    let tight_at_one = surroundings::enclosure(eye, |p| {
        (p != BlockPos::new(0, 1, 0)).then_some(Surface::Stone)
    });
    let far_shell = surroundings::enclosure(eye, |p| {
        let inside = p.x.abs() < 12 && (p.y - 1).abs() < 12 && p.z.abs() < 12;
        (!inside).then_some(Surface::Stone)
    });
    let beyond_reach = surroundings::enclosure(eye, |p| {
        let inside = p.x.abs() <= 12 && (p.y - 1).abs() <= 12 && p.z.abs() <= 12;
        (!inside).then_some(Surface::Stone)
    });

    assert!(floor_only > 0.0 && floor_only < 0.25, "floor={floor_only}");
    assert!(
        roof_and_floor > floor_only && roof_and_floor < 0.45,
        "roof_and_floor={roof_and_floor}"
    );
    assert!(
        tight_room > 0.7 && tight_room <= surroundings::MAX_ENCLOSURE,
        "tight_room={tight_room}"
    );
    assert!(
        (tight_at_one - surroundings::MAX_ENCLOSURE).abs() < 1e-6,
        "tight_at_one={tight_at_one}"
    );
    assert!(
        far_shell > 0.0 && far_shell < 0.15,
        "极远固体不应误报全封闭: far_shell={far_shell}"
    );
    assert_eq!(beyond_reach, 0.0, "超出探测距离应为零");
}

#[test]
fn apply_settings_syncs_all_spatial_audio_modes() {
    let mut sfx = Sfx::default();
    let mut settings = mw_ui::Settings::default();
    for (ui_mode, audio_mode) in [
        (SpatialAudioMode::Auto, SpatialMode::Auto),
        (SpatialAudioMode::Binaural, SpatialMode::Binaural),
        (SpatialAudioMode::Surround, SpatialMode::Surround),
        (SpatialAudioMode::Stereo, SpatialMode::Stereo),
    ] {
        settings.audio.spatial_mode = ui_mode;
        sfx.apply_settings(&settings);
        assert_eq!(sfx.mixer.spatial_mode(), audio_mode);
    }
}

#[test]
fn update_forwards_pitch_enclosure_and_spatial_mode_to_plays() {
    let (mut game, mut sfx, log) = rig();
    game.player_mut().body.can_fly = true;
    game.player_mut().body.flying = true;
    // 先置身于高空全露天位置，并等待所在区块加载完成，确保周围探测半径内全是空气。
    game.player_mut().teleport(glam::Vec3::new(0.5, 180.0, 0.5));
    game.player_mut().look.yaw = 0.0;
    game.player_mut().look.pitch = 0.0;
    let mut base_out = game.frame(&FrameInput::default(), 1.0 / 60.0);
    let eye = (game.player().body.pos + glam::DVec3::Y)
        .as_vec3()
        .to_array();
    let [ex, ey, ez] = eye.map(|v| v.floor() as Coord);
    for _ in 0..500 {
        base_out = game.frame(&FrameInput::default(), 1.0 / 60.0);
        if game.block(BlockPos::new(ex, ey, ez)).is_some() && game.stream_is_idle() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(
        game.block(BlockPos::new(ex, ey, ez)),
        Some(mw_world::AIR),
        "测试眼位所在区块应已加载且为空气"
    );
    let above = [eye[0], eye[1] + 5.0, eye[2]].map(f64::from);

    let mut settings = mw_ui::Settings::default();
    settings.audio.spatial_mode = SpatialAudioMode::Binaural;
    sfx.apply_settings(&settings);

    let level_play = emit_splash_at(&game, &mut sfx, &log, &mut base_out, 0.0, above);
    let up_play = emit_splash_at(&game, &mut sfx, &log, &mut base_out, FRAC_PI_4, above);
    let down_play = emit_splash_at(&game, &mut sfx, &log, &mut base_out, -FRAC_PI_4, above);

    assert_eq!(level_play.space.mode, SpatialMode::Binaural);
    assert_eq!(up_play.space.mode, SpatialMode::Binaural);
    assert!(
        level_play.space.dir[1] > up_play.space.dir[1] + 0.1,
        "抬头时正上方声源仰角分量应减小: level={:?}, up={:?}",
        level_play.space.dir,
        up_play.space.dir
    );
    assert!(
        up_play.space.dir[2] > level_play.space.dir[2] + 0.3
            && level_play.space.dir[2] > down_play.space.dir[2] + 0.3,
        "正上方声源前向分量应随抬头增大、低头减小: up={:?}, level={:?}, down={:?}",
        up_play.space.dir,
        level_play.space.dir,
        down_play.space.dir
    );

    // 切到环绕模式并在玩家眼位四周砌出全封闭石室，验证混响比例高于露天。
    settings.audio.spatial_mode = SpatialAudioMode::Surround;
    sfx.apply_settings(&settings);
    let stone = game.registry().lookup("base:stone").unwrap();
    for (dx, dy, dz) in [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ] {
        assert!(
            game.set_block(BlockPos::new(ex + dx, ey + dy, ez + dz), stone)
                .is_some(),
            "石室方块写入失败"
        );
    }
    let room_play = emit_splash_at(&game, &mut sfx, &log, &mut base_out, 0.0, above);
    assert_eq!(room_play.space.mode, SpatialMode::Surround);
    assert_eq!(
        level_play.space.reverb_mix, 0.0,
        "高空全露天（已加载空气）混响比例应为 0"
    );
    assert!(
        room_play.space.reverb_mix > level_play.space.reverb_mix + 0.5,
        "封闭石室混响比例应显著高于露天: open={}, room={}",
        level_play.space.reverb_mix,
        room_play.space.reverb_mix
    );
}
