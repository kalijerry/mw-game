//! 叠加界面的测试：命令对真实游戏生效，各种状态的画面画得出来。
use super::{HudInfo, Overlay};
use crate::{gameui::GameUi, survival::Mode};
use mw_chat::{parse, Submitted};
use mw_play::VoxelGame;
use mw_stream::StreamConfig;
use mw_ui::Settings;
use mw_world::{BlockRegistry, Chunk, ChunkPos, ChunkSource, LocalPos};
use std::sync::Arc;
struct Pending;

impl ChunkSource for Pending {
    fn generate(&self, _: ChunkPos) -> Chunk {
        unreachable!("区块由测试装入")
    }
    fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

/// 联机局，装进脚下一圈带石头地面的区块：界面层的测试不用开世界。
pub(super) fn rig() -> (Overlay, VoxelGame, GameUi) {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_remote(
        &Default::default(),
        Arc::new(Pending),
        glam::Vec3::ZERO,
        cfg,
        Default::default(),
    )
    .unwrap();
    let stone = game.registry().lookup("base:stone").unwrap();
    game.apply_remote_spawn([8.5, 2.0, 8.5]);
    for cx in -1..=1 {
        for cz in -1..=1 {
            let mut floor = Chunk::default();
            for x in 0..16 {
                for z in 0..16 {
                    floor.set(LocalPos::new(x, 0, z), stone);
                }
            }
            game.apply_remote_chunk(ChunkPos::new(cx, 0, cz), floor);
            game.apply_remote_chunk(ChunkPos::new(cx, 1, cz), Chunk::default());
        }
    }
    let ui = GameUi::new(Settings::default()).unwrap();
    (Overlay::new(None), game, ui)
}

pub(super) fn say(o: &mut Overlay, g: &mut VoxelGame, u: &mut GameUi, line: &str) -> String {
    let before = o.chat.log.len();
    let sub = match parse(line) {
        Ok(c) => Submitted::Command(c),
        Err(e) => Submitted::Invalid(e),
    };
    o.submit(sub, g, u);
    let all = o.chat.log.recent(100, 0);
    all[before.min(all.len())..]
        .iter()
        .map(|l| l.text.clone())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn gamemode_give_clear_and_fly_follow_the_mode() {
    let (mut o, mut g, mut u) = rig();
    assert!(say(&mut o, &mut g, &mut u, "/give stone 5").contains("/cheats on"));
    assert!(say(&mut o, &mut g, &mut u, "/fly").contains("/cheats on"));
    say(&mut o, &mut g, &mut u, "/cheats on");
    assert!(say(&mut o, &mut g, &mut u, "/give stone 2").contains("已给你"));
    say(&mut o, &mut g, &mut u, "/clear");
    assert!(say(&mut o, &mut g, &mut u, "/fly on").contains("开启"));
    assert!(g.player().body.can_fly && g.flying());
    assert!(say(&mut o, &mut g, &mut u, "/fly off").contains("关闭"));
    assert!(
        g.player().body.can_fly && !g.flying(),
        "/fly off 后应保留飞行权限"
    );
    assert!(say(&mut o, &mut g, &mut u, "/fly on").contains("开启"));
    say(&mut o, &mut g, &mut u, "/cheats off");
    assert!(!g.player().body.can_fly && !g.flying(), "关作弊回收飞行");
    assert!(say(&mut o, &mut g, &mut u, "/gamemode creative").contains("/cheats on"));
    assert_eq!(u.mode(), Mode::Survival, "生存无作弊时不能自己切到创造");
    say(&mut o, &mut g, &mut u, "/cheats on");
    assert!(say(&mut o, &mut g, &mut u, "/gamemode creative").contains("创造"));
    assert_eq!(u.mode(), Mode::Creative);
    assert!(g.player().body.can_fly);
    assert!(say(&mut o, &mut g, &mut u, "/fly on").contains("开启"));
    assert!(g.flying());
    assert!(say(&mut o, &mut g, &mut u, "/clear").contains("清空"));
    assert!(u.player().inv.slots().iter().all(Option::is_none));
    assert!(say(&mut o, &mut g, &mut u, "/give stone 5").contains("5"));
    let slots = u.player().inv.slots();
    assert!(slots.iter().flatten().any(|s| s.count == 5));
    assert!(say(&mut o, &mut g, &mut u, "/give nosuchthing").contains("没有"));
    say(&mut o, &mut g, &mut u, "/cheats off");
    assert!(say(&mut o, &mut g, &mut u, "/gm s").contains("生存"));
    assert!(!g.player().body.can_fly && !g.flying());
    say(&mut o, &mut g, &mut u, "/cheats on");
    assert!(g.player().body.can_fly, "作弊开着，生存模式也许飞行");
}

fn frame(o: &Overlay, ctx: &egui::Context) -> usize {
    frame_with(o, ctx, None)
}

/// 画一帧，返回顶点总数。
pub(super) fn frame_with(
    o: &Overlay,
    ctx: &egui::Context,
    vitals: Option<mw_play::VitalsView>,
) -> usize {
    frame_with2(o, ctx, vitals, None)
}

fn hud_for(
    pos: glam::DVec3,
    vitals: Option<mw_play::VitalsView>,
    hunger: Option<mw_play::HungerView>,
) -> HudInfo<'static> {
    HudInfo {
        biome: "",
        pos,
        yaw: 1.0,
        pitch: 0.2,
        creative: true,
        flying: true,
        sprinting: true,
        speed: 10.,
        speed_scale: 2.,
        cruise: None,
        loaded: 100,
        meshes: 50,
        notice: Some("背包已满"),
        build: "test",
        present: "",
        frame_ms: 0.,
        gpu_ms: None,
        vitals,
        hunger,
        hotbar: None,
        gui_scale: 1.,
        fps_line: None,
        fps: 0.,
        prompt_hint: None,
        dash: Vec::new(),
        vehicle_hud: None,
        in_lava: false,
        hurt_flash: 0.,
        extra: Vec::new(),
        look: mw_ui::skin::Look::Dark,
        reduced_motion: false,
        has_xp: false,
        look_rect: None,
        touch_rects: Vec::new(),
        combat: None,
        toasts: Vec::new(),
        toast_queued: 0,
        frozen_badge: None,
        space_hud: None,
        phase_sec: 0.0,
        skin: None,
    }
}

pub(super) fn frame_with2(
    o: &Overlay,
    ctx: &egui::Context,
    vitals: Option<mw_play::VitalsView>,
    hunger: Option<mw_play::HungerView>,
) -> usize {
    let info = hud_for(glam::DVec3::new(10.5, 64., -3.2), vitals, hunger);
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280., 800.),
        )),
        ..Default::default()
    };
    let out = ctx.run_ui(raw, |root| o.draw(root.ctx(), &info));
    ctx.tessellate(out.shapes, 1.0)
        .iter()
        .map(|p| match &p.primitive {
            egui::epaint::Primitive::Mesh(m) => m.vertices.len(),
            _ => 0,
        })
        .sum()
}

#[test]
fn every_overlay_state_draws_something() {
    let (mut o, mut g, mut u) = rig();
    let ctx = egui::Context::default();
    assert!(frame(&o, &ctx) > 0, "plain HUD");
    o.debug = true;
    assert!(frame(&o, &ctx) > 0, "debug panel");
    say(&mut o, &mut g, &mut u, "/pos");
    o.chat.open("/ti");
    assert!(frame(&o, &ctx) > 0, "chat open with completions");
    o.chat.close();
    o.map.open_at_player();
    o.map.hover = Some((400., 300.));
    assert!(frame(&o, &ctx) > 0, "full map");
    o.shown = false;
    o.map.open = false;
    frame(&o, &ctx);
}

#[test]
fn update_explores_the_map_and_right_click_adds_a_waypoint() {
    let (mut o, mut g, _u) = rig();
    let mut explored = false;
    for _ in 0..600 {
        g.frame(&Default::default(), 1. / 60.);
        o.update(&g, 1. / 60., 0., false);
        explored = !o.cache.is_empty();
        if explored && g.player().body.on_ground {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(explored, "loaded chunks should show up on the map");
    o.map.open_at_player();
    let info = hud_for(g.player().body.pos, None, None);
    o.map.hover = Some((640., 400.));
    let note = o.waypoint_at_hover((1280., 800.), &info).expect("added");
    assert!(note.contains("路标1"));
    o.map.hover = Some((1.0, 1.0));
    assert!(o.waypoint_at_hover((1280., 800.), &info).is_none());
}

#[test]
fn keys_open_chat_and_swallow_escape() {
    use super::Press;
    use winit::keyboard::KeyCode as K;
    let (mut o, mut g, mut u) = rig();
    o.cheats = true;
    assert!(matches!(o.key(K::KeyT, None, false, false), Press::Pass));
    assert!(matches!(
        o.key(K::Slash, Some("/"), false, true),
        Press::Used(None)
    ));
    assert_eq!(o.chat.line.text(), "/");
    for c in ["gamemode", " ", "creative"] {
        o.key(K::KeyA, Some(c), false, true);
    }
    let Press::Used(Some(sent)) = o.key(K::Enter, Some("\r"), false, true) else {
        panic!("enter should submit");
    };
    o.submit(sent, &mut g, &mut u);
    assert_eq!(u.mode(), Mode::Creative);
    assert!(!o.chat.is_open());
    assert!(
        o.take_swallow(),
        "the Enter that closed the chat must not reach the menu"
    );
    assert!(!o.take_swallow());
    o.key(K::KeyM, None, false, true);
    assert!(o.map.open && o.captures());
    o.key(K::Escape, None, false, true);
    assert!(!o.map.open && o.take_swallow());
    o.key(K::F3, None, false, true);
    o.key_up(K::F3);
    assert!(o.debug);
    o.key(K::F6, None, false, true);
    assert!(o.probe_panel);
    o.key(K::F6, None, false, true);
    assert!(!o.probe_panel);
}
