//! `--audit 目录`：无窗口自查。按场景驱动真实的单机界面与世界，逐项截图并写出 `REPORT.md`。
//!
//! 每个场景都走和玩家一样的路径（瞄准、右键、按 E），不直接调用内部接口，
//! 所以“放不下、打不开、窗口空白”这类问题会表现为报告里的失败行。
//! 有任何失败行时以非零状态退出，供发版前的工作流拦截。
//!
//! 环境变量：`MW_AUDIT_SEED` 种子（默认 7），`MW_AUDIT_ONLY=casting` 只跑砂床一段，
//! `MW_AUDIT_ONLY=blocks` 只跑可交互方块，`blocks-a` 和 `blocks-b` 各跑其中一半，
//! `world` 跑完整自查中其余全部场景。`MW_AUDIT_ONLY=hall` 只跑照图纸搭厂房，
//! `MW_AUDIT_ONLY=parts` 只跑大型设备逐件右键，`beyond` 只跑引力压机、跃迁门和统筹台。
//! `MW_AUDIT_LIST=键,键` 让放置和可交互方块两段只查这几样。`MW_AUDIT_ONLY=chain` 给点名的机器
//! 接电、投料、取成品。
//! `MW_AUDIT_SAVE=目录` 改为打开自动代玩留下的存档，
//! 逐台走到它摆下的设备跟前截图、开窗；存档会被写入，先复制一份再用。

use crate::{voxel_ui::VoxelUi, voxel_view as view};
use glam::Vec3;
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_scene::scene::Frame;
use mw_stream::StreamConfig;
use std::path::{Path, PathBuf};

mod beyond;
mod blocks;
mod casting;
#[cfg(feature = "factory")]
mod chain;
#[cfg(feature = "factory")]
mod hall;
mod link;
mod ops;
mod parts;
mod place;
#[cfg(feature = "factory")]
mod process_sample;
mod scenes;
mod tour;

const SIZE: [u32; 2] = [1280, 800];

/// `MW_AUDIT_LIST` 点了名时只查名单里的键，带不带 `base:` 都认。
pub(super) fn listed(name: &str) -> bool {
    let short = name.strip_prefix("base:").unwrap_or(name);
    std::env::var("MW_AUDIT_LIST").map_or(true, |list| list.split(',').any(|k| k == short))
}

/// 驱动游戏、界面和渲染器的一次自查会话。
pub(crate) struct Audit {
    pub game: VoxelGame,
    link: link::Link,
    pub vui: VoxelUi,
    pub gpu: Renderer,
    pub dir: PathBuf,
    /// 报告行：`ok` 或 `FAIL` 开头。
    pub lines: Vec<String>,
    pub fails: usize,
    pub time: f32,
    /// 掉落物、生物和机器的立体造型，和正式客户端走同一条路。
    moving: crate::moving::Moving,
    /// 字体只装一次，窗口才画得出汉字。
    pub ctx: egui::Context,
}

impl Audit {
    pub fn ok(&mut self, what: &str) {
        self.lines.push(format!("- ok　{what}"));
    }

    pub fn fail(&mut self, what: &str) {
        self.fails += 1;
        self.lines.push(format!("- **FAIL**　{what}"));
    }

    pub fn check(&mut self, good: bool, what: &str) {
        if good {
            self.ok(what)
        } else {
            self.fail(what)
        }
    }

    /// 推进一帧（含界面逻辑与网格上传）。
    pub fn frame(&mut self, input: &FrameInput) -> mw_play::FrameOutput {
        let mut notices = self.link.receive(&mut self.game, &mut self.vui);
        self.vui.set_online(true);
        let mut out = self.vui.frame(&mut self.game, input, 1. / 60.);
        notices.extend(self.link.send(&mut self.game, &mut self.vui, 1. / 60.));
        out.notices.extend(notices);
        view::upload(&mut self.gpu, &mut self.game, &mut out);
        view::set_environment(&mut self.gpu, &out.environment);
        out
    }

    pub fn idle(&mut self, frames: usize) {
        for _ in 0..frames {
            self.frame(&FrameInput::default());
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    /// 把世界时钟拨到 `hours`（0..24）并冻结，渲染与光照都按游戏里的时刻走。
    pub fn set_hour(&mut self, hours: f32) {
        for line in [format!("/time set {hours}"), "/time stop".into()] {
            if let Err(e) = self.command(&line) {
                self.fail(&e);
            }
        }
        self.time = hours / 24.;
        self.sync();
    }

    /// 等区块与光照流水线空闲、玩家站稳。
    pub fn settle(&mut self) {
        self.pass_ui();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
        let mut calm = 0;
        while std::time::Instant::now() < deadline && calm < 20 {
            let out = self.frame(&FrameInput::default());
            let s = self.game.stats();
            let busy =
                s.generating + s.meshing + s.lighting > 0 || !self.game.player().body.on_ground;
            calm = if out.meshes.is_empty() && !busy {
                calm + 1
            } else {
                0
            };
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// 把视线转向 `target`。
    pub fn aim(&mut self, target: Vec3) {
        let eye = self.game.player().body.pos + glam::DVec3::Y * 1.62;
        let d = (target.as_dvec3() - eye).as_vec3().normalize_or_zero();
        let look = &mut self.game.player_mut().look;
        look.yaw = d.x.atan2(-d.z);
        look.pitch = d.y.asin();
    }

    /// 按一个界面键并立刻让界面处理掉（否则事件会留到下一次绘制才生效）。
    pub fn press(&mut self, key: mw_ui::Key) {
        self.vui.ui.push_events([mw_ui::UiEvent::Key(key)]);
        self.pass_ui();
    }

    /// 只跑一遍界面逻辑，不画。界面第一次跑会按窗口大小重排并关掉开着的窗口，
    /// 所以进世界后要先跑一次，免得第一张窗口截图是空的。
    pub fn pass_ui(&mut self) {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(SIZE[0] as f32, SIZE[1] as f32),
            )),
            ..Default::default()
        };
        let ctx = self.ctx.clone();
        let full = self.vui.run(&mut self.game, &ctx, raw, &|_| {});
        // 这一帧不画，但新字形的贴图更新要交给渲染器，不然截图里那个字是空的。
        self.gpu.apply_egui_textures(full.textures_delta);
        let _ = self.vui.take_actions();
    }

    /// 画一帧界面并存成 PNG；返回文件名。
    pub fn shot(&mut self, name: &str) -> Result<(), String> {
        let out = self.frame(&FrameInput::default());
        self.gpu.time_of_day = self.time;
        let ctx = self.ctx.clone();
        let rect =
            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(SIZE[0] as f32, SIZE[1] as f32));
        let frame = Frame {
            eye: out.camera.eye,
            forward: self.game.player().look.direction(),
            up: Vec3::Y,
            seconds: 0.,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 0.,
            far: 0.,
        };
        let actors = self.game.actor_instances(1.);
        self.moving
            .draw(&mut self.gpu, &mut self.game, &actors, &frame);
        // 同一个上下文先跑两遍：第一遍让界面按窗口大小重排，第二遍才是最终画面。
        for _ in 0..2 {
            let raw = egui::RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            };
            let full = self.vui.run(&mut self.game, &ctx, raw, &|_| {});
            let path = self.dir.join(format!("{name}.png"));
            self.gpu.draw(&frame, &ctx, full, Some(&path))?;
        }
        self.lines.push(format!("  - 截图 `{name}.png`"));
        Ok(())
    }
}

fn open_audit(
    dir: &Path,
    compat: bool,
    tier: mw_graphics::voxel::pack::Tier,
) -> Result<Audit, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut gpu = Renderer::offscreen(SIZE, compat)?;
    let cfg = StreamConfig {
        radius_h: 6,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    };
    let seed = std::env::var("MW_AUDIT_SEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(7);
    let (models, problems) = crate::voxel_pack::models();
    problems.iter().for_each(|p| eprintln!("{p}"));
    let save = tour::save_dir();
    let (link, game) = link::open(&models, save.as_deref(), seed, cfg)?;
    for line in view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), tier)? {
        eprintln!("{line}");
    }
    view::fit_fog(&mut gpu, 6);
    let vui = VoxelUi::in_world(&game)?;
    let ctx = egui::Context::default();
    crate::storage::fonts(&ctx);
    Ok(Audit {
        game,
        link,
        vui,
        gpu,
        dir: dir.to_path_buf(),
        lines: Vec::new(),
        fails: 0,
        time: 0.5,
        moving: Default::default(),
        ctx,
    })
}

pub fn run(dir: &Path, compat: bool, tier: mw_graphics::voxel::pack::Tier) -> Result<(), String> {
    let mut a = open_audit(dir, compat, tier)?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
    while !a.game.remote_ready() {
        if std::time::Instant::now() > deadline {
            return Err("自查世界迟迟进不去".into());
        }
        a.idle(1);
    }
    a.settle();
    match tour::save_dir() {
        Some(save) => tour::all(&mut a, &save)?,
        None => scenes::all(&mut a)?,
    }
    let mut text = String::from("# 自查报告\n\n");
    text += &format!("失败 {} 项。\n\n", a.fails);
    text += &a.lines.join("\n");
    text.push('\n');
    std::fs::write(dir.join("REPORT.md"), &text).map_err(|e| e.to_string())?;
    println!("{text}");
    if a.fails > 0 {
        return Err(format!("自查有 {} 项失败", a.fails));
    }
    Ok(())
}
