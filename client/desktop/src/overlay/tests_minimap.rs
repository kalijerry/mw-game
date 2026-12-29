//! 屏幕上的小地图要跟得上缓存：走动、改方块、关掉再打开、换维度之后都与整张重画相同。

use super::hud::HudInfo;
use super::tests::rig;
use super::*;
use glam::DVec3;
use mw_map::{render, Viewport};
use mw_world::{BlockPos, BlockRegistry};

/// 一份什么都没发生的 HUD 信息。
pub(super) fn info_at(pos: DVec3) -> HudInfo<'static> {
    HudInfo {
        biome: "",
        pos,
        yaw: 0.,
        pitch: 0.,
        creative: false,
        flying: false,
        sprinting: false,
        speed: 0.,
        speed_scale: 1.,
        cruise: None,
        loaded: 0,
        meshes: 0,
        notice: None,
        build: "t",
        present: "",
        frame_ms: 0.,
        gpu_ms: None,
        vitals: None,
        hunger: None,
        hotbar: None,
        gui_scale: 1.,
        fps_line: None,
        fps: 0.,
        prompt_hint: None,
        dash: Vec::new(),
        vehicle_hud: None,
        in_lava: false,
        hurt_flash: 0.,
        command_card_top: None,
        extra: Vec::new(),
        look: mw_ui::skin::Look::Dark,
        reduced_motion: false,
        xp_total: None,
        xp_level: 0,
        xp_ratio: 0.0,
        look_rect: None,
        touch_rects: Vec::new(),
        combat: None,
        toasts: Vec::new(),
        toast_queued: 0,
        frozen_badge: None,
        space_hud: None,
        phase_sec: 0.0,
        skin: None,
        pure_base: false,
        mainline: None,
        quest_goal: None,
        expedition: None,
        magic: None,
        bio: None,
        status_effects: Vec::new(),
        instruments: Default::default(),
    }
}

/// 画一帧，返回这一帧上传的小地图像素；没上传时为 `None`。
fn draw(o: &Overlay, ctx: &egui::Context, pos: DVec3) -> Option<Vec<u8>> {
    let info = info_at(pos);
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280., 800.),
        )),
        ..Default::default()
    };
    let out = ctx.run_ui(input, |root| {
        o.draw(root.ctx(), &info);
    });
    let side = MINI_PX as usize;
    out.textures_delta.set.iter().find_map(|(_, d)| {
        let egui::ImageData::Color(c) = &d.image;
        (c.size == [side, side]).then(|| c.pixels.iter().flat_map(|p| p.to_array()).collect())
    })
}

#[test]
fn the_minimap_on_screen_always_matches_a_whole_redraw() {
    let (mut o, mut game, _) = rig();
    let ctx = egui::Context::default();
    let stone = game.registry().lookup("base:stone").unwrap();
    let mut shown = None;
    let (mut offset, mut frame, mut explored) = (DVec3::ZERO, 0, 0);
    // 载入有快有慢：等地图有了内容再开始数。
    while explored < 300 {
        frame += 1;
        assert!(frame < 5000, "地图一直是空的");
        game.frame(&Default::default(), 1. / 60.);
        if explored > 0 || !o.cache.is_empty() {
            explored += 1;
        } else {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let at = mw_player::cell_at(game.player().body.pos);
        match explored % 50 {
            10 => o.minimap = false,
            20 => o.minimap = true,
            30 => o.enter_dimension("base-nether".into()),
            n if n % 3 == 1 => {
                let p = BlockPos::new(at.x + n - 25, at.y + 20 + n % 4, at.z + n % 7);
                let _ = game.set_block(p, stone);
            }
            n if n % 3 == 2 => offset += DVec3::new(0.75, 0., -0.5),
            _ => {}
        }
        // 换维度的那一帧先画再更新，更新会切回宿主所在的维度。
        if explored % 50 != 30 {
            o.update(&game, 1. / 60., 0., false);
        }
        let pos = game.player().body.pos + offset;
        shown = draw(&o, &ctx, pos).or(shown);
        if o.minimap {
            let view = Viewport::new((pos.x, pos.z), 1., (MINI_PX, MINI_PX));
            assert!(
                shown.as_ref() == Some(&render(&o.cache, &view).rgba),
                "第 {frame} 帧小地图没跟上"
            );
        }
    }
}
