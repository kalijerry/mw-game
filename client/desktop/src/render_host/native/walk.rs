//! 离屏键鼠走查。只在显式构建测试宿主且具备图形设备时运行。
use super::*;
use crate::render_host::{preference, Feed, SceneSink};
use crate::tool_world::ToolWorld;
use glam::{DVec3, Vec2, Vec3};
use mw_play::bench::probe::{playable_ready, verify_controls_with, DT};
use mw_ui::{
    i18n::tr,
    menu::{Menu, Page},
    settings::GraphicsBackend,
    Button, DrawCmd, DrawList, Key, Settings, Title, TitleAction, UiEvent,
};
use std::time::{Duration, Instant};

const SIZE: [u32; 2] = [960, 720];
const EXTENT: (f32, f32) = (960., 720.);

fn click(list: &DrawList, key: &str) -> [UiEvent; 3] {
    let label = tr(key);
    let (x, y) = list
        .cmds
        .iter()
        .find_map(|cmd| match cmd {
            DrawCmd::Text { x, y, text, .. } if *text == label => Some((*x, *y + 6.)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("缺少控件 {label}"));
    [
        UiEvent::Move { x, y },
        UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
        UiEvent::Release {
            button: Button::Left,
        },
    ]
}

fn settings(old: Settings, key: &str) -> Settings {
    let mut menu = Menu::new(EXTENT, old);
    let mut list = DrawList::default();
    menu.draw(&mut list);
    for e in click(&list, "ui.menu.settings") {
        menu.event(&e);
    }
    assert_eq!(menu.page, Page::Settings);
    for key in ["settings.tab.lighting", key] {
        let mut list = DrawList::default();
        menu.draw(&mut list);
        for e in click(&list, key) {
            menu.event(&e);
        }
    }
    menu.event(&UiEvent::Key(Key::Escape));
    Settings::from_json(&menu.settings.to_json()).unwrap()
}

fn create(s: Settings) -> i64 {
    let mut title = Title::new(EXTENT, s, false);
    let mut list = DrawList::default();
    title.draw(&mut list);
    for e in click(&list, "ui.title.new_world") {
        title.event(&e);
    }
    for c in "2026".chars() {
        title.event(&UiEvent::Char(c));
    }
    let mut list = DrawList::default();
    title.draw(&mut list);
    for e in click(&list, "ui.title.create") {
        for a in title.event(&e) {
            if let TitleAction::CreateWorld { seed_text, .. } = a {
                return seed_text.parse().unwrap();
            }
        }
    }
    panic!("创建操作没有送出")
}

fn paint(ctx: &egui::Context, s: &Settings) -> egui::FullOutput {
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(EXTENT.0, EXTENT.1),
        )),
        ..Default::default()
    };
    ctx.run_ui(raw, |root| {
        let mut list = DrawList::default();
        Menu::new(EXTENT, s.clone()).draw(&mut list);
        let id = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("pause"));
        mw_uipaint::paint_with_skin(
            &root.ctx().layer_painter(id),
            &list,
            1.,
            egui::Vec2::ZERO,
            &mw_uipaint::FlatIcons,
            None,
        );
    })
}

fn view(eye: DVec3, forward: Vec3) -> Frame<'static> {
    Frame {
        eye,
        forward,
        up: Vec3::Y,
        seconds: 0.,
        landscape: &[],
        structures: &[],
        moving: &[],
        revision: 1,
        fov: 75.,
        far: 220.,
    }
}

fn legacy(s: &Settings) -> Result<(), String> {
    let mut gpu = mw_graphics::Renderer::offscreen_with_preference(
        SIZE,
        false,
        preference(s.graphics_backend),
    )?;
    let ctx = egui::Context::default();
    gpu.draw(&view(DVec3::ZERO, Vec3::NEG_Z), &ctx, paint(&ctx, s), None)
}

#[test]
#[ignore = "需要本机管线及图形设备"]
fn headless_keyboard_mouse() -> Result<(), String> {
    let mut s = Settings::default();
    legacy(&s)?;
    s = settings(s, "settings.renderer.pipeline.name");
    assert_eq!(
        s.graphics_backend.for_platform(),
        GraphicsBackend::NativePipeline
    );
    let mut host = Native::new(None, SIZE, false, false)?;
    let (models, _) = crate::voxel_pack::models();
    let cfg = mw_stream::StreamConfig {
        radius_h: 2,
        radius_v: 2,
        threads: 3,
        lod: vec![],
        ..Default::default()
    };
    let mut world = ToolWorld::create(&models, create(s.clone()), cfg)?;
    host.open_bench(&world.game, mw_graphics::voxel::pack::Tier::Baseline)?;
    let mut feed = Feed::default();
    let ctx = egui::Context::default();
    let start = Instant::now();
    let mut edited = false;
    let mut changed = false;
    let mut rebuild = 0;
    loop {
        if start.elapsed() > Duration::from_secs(100) {
            return Err("走查超时".into());
        }
        let mut out = world.frame(
            &mw_player::FrameInput {
                mouse_delta: Vec2::new(5., 0.),
                ..Default::default()
            },
            DT,
        );
        changed |= edited && (!out.meshes.is_empty() || !out.removed.is_empty());
        feed.upload(&mut host, &mut world.game, &mut out, |_, _, _| {})?;
        let f = view(out.camera.eye, world.game.player().look.direction());
        feed.draw(
            &mut host,
            &out,
            &f,
            DT,
            WindowDraw {
                ctx: &ctx,
                full: Default::default(),
                shot: None,
                targets: None,
            },
        )?;
        if playable_ready(&world.game) && world.game.stream_is_idle() && host.world.resident() > 0 {
            if !edited {
                let (moved, broken, placed) =
                    verify_controls_with(&mut world.game, &mut |g, out| {
                        changed |= !out.meshes.is_empty() || !out.removed.is_empty();
                        feed.upload(&mut host, g, out, |_, _, _| {})
                    })?;
                eprintln!("移动 {moved:.3}，拆除 {broken:?}，放置 {placed:?}");
                edited = true;
            } else if changed && rebuild == 0 {
                host.draw(&f, &ctx, paint(&ctx, &s), None)?;
                host.suspend_window();
                assert!(host.size.contains(&0));
                host.resize([641, 357]);
                host.rebuild(None, SIZE)?;
                feed.skip();
                rebuild = 1;
            } else if rebuild > 0 {
                host.wait_frame()?;
                assert_eq!(host.reply.failures, 0);
                assert_eq!(host.reply.gpu_world, host.world.stamp.world);
                assert_eq!(host.reply.gpu_frame, host.reply.frame);
                if host.flags & 8 != 0 {
                    assert_eq!(host.reply.groups, host.reply.tiles);
                }
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    drop(host);
    s = settings(s, "settings.renderer.builtin.name");
    s = settings(s, "settings.val.backend_vulkan");
    assert_eq!(s.graphics_backend, GraphicsBackend::Vulkan);
    legacy(&s)
}
