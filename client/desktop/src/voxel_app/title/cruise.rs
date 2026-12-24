//! 主界面冷启动轻量化 3D 实景巡航（落日海岬与示范工坊地标）与低配/手机回退策略。
//!
//! - 退出世界返回主界面时优先延续 `TitleBackdrop` 环视；
//! - 首次冷启动高/中画质（`ShaderTier::Medium` 及以上且非移动/窄屏且未开「减弱动态效果」）
//!   展示纯轻量 `Frame::structures` 实时 3D 慢镜巡航，无完整模拟线程、零区块编译开销；
//! - 低配画质（`Basic`/`Low`）、移动端/窄屏（`Compact`）或「减弱动态效果」自动回退至静态景深氛围图。

use super::super::backdrop::TitleBackdrop;
use glam::Vec3;
use mw_scene::scene::Cube;
use mw_ui::settings::{Settings, ShaderTier};
use mw_ui::tokens::Breakpoint;

/// 3D 实景巡航使用的独立场景版本号；切离巡航或进入世界时恢复为 `1` 自动清空结构缓冲。
pub(super) const CRUISE_REVISION: u64 = 2;
/// 巡航默认夕阳黄昏时段（0.25 附近暖琥珀夕照）。
pub(super) const CRUISE_TIME_OF_DAY: f32 = 0.255;

/// 主界面背景运行模式。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum TitleBackgroundMode {
    /// 退出世界后延续既有 3D 世界安全环视视角。
    WorldBackdrop(TitleBackdrop),
    /// 冷启动高/中画质轻量化 3D 实景慢镜巡航。
    LiveCruise3D,
    /// 低配画质、移动端/窄屏或「减弱动态效果」下的静态景深氛围图。
    StaticFallback,
}

/// 根据遗留背景、画质档位、无障碍设置、视口断点与平台判定标题背景模式。
pub(super) fn select_background_mode(
    backdrop: Option<TitleBackdrop>,
    settings: &Settings,
    view: (f32, f32),
    is_mobile: bool,
) -> TitleBackgroundMode {
    if let Some(b) = backdrop {
        return TitleBackgroundMode::WorldBackdrop(b);
    }
    let compact = Breakpoint::from_size(view.0, view.1) == Breakpoint::Compact;
    let low_tier = matches!(settings.shaders, ShaderTier::Basic | ShaderTier::Low);
    if is_mobile || compact || low_tier || settings.accessibility.reduces_motion() {
        TitleBackgroundMode::StaticFallback
    } else {
        TitleBackgroundMode::LiveCruise3D
    }
}

use std::sync::Arc;

/// 轻量化预设 3D 实景巡航场景（落日海岬 + 小型示范工坊与灯塔地标）。
pub(super) struct CruiseScene {
    pub(super) structures: Arc<[Cube]>,
}

impl CruiseScene {
    /// 构建静态海岬地形、石砌码头、暮色锻坊与发光炉火地标。
    pub(super) fn new() -> Self {
        let mut s = Vec::with_capacity(96);
        let push = |out: &mut Vec<Cube>, c: [f64; 3], sz: [f32; 3], color: u32, glow: f32| {
            out.push(Cube {
                center: c,
                size: sz,
                color,
                glow,
            });
        };

        // 深海海面与远景暗礁。
        push(&mut s, [0.0, -1.2, 0.0], [180.0, 1.0, 180.0], 0x182b3a, 0.0);
        push(&mut s, [18.0, 1.2, -26.0], [16.0, 4.5, 14.0], 0x2a3540, 0.0);
        push(
            &mut s,
            [-24.0, 0.8, -22.0],
            [12.0, 3.6, 10.0],
            0x26313b,
            0.0,
        );

        // 阶梯状板岩海岬悬崖与草坡台地。
        push(&mut s, [0.0, 0.8, 0.0], [22.0, 3.2, 18.0], 0x35414b, 0.0);
        push(&mut s, [1.0, 3.0, -1.0], [16.0, 2.2, 14.0], 0x3f4c56, 0.0);
        push(&mut s, [1.5, 4.4, -1.0], [14.5, 0.8, 12.5], 0x3c5848, 0.0);
        push(&mut s, [-6.0, 2.2, 4.0], [9.0, 2.4, 8.0], 0x3a4751, 0.0);
        push(&mut s, [-6.0, 3.5, 4.0], [8.4, 0.6, 7.4], 0x43624f, 0.0);

        // 木石栈桥与泊位灯柱。
        push(&mut s, [-11.5, 0.6, 6.0], [8.0, 0.6, 2.6], 0x6b513a, 0.0);
        push(&mut s, [-14.8, 1.8, 4.9], [0.45, 2.4, 0.45], 0x4b3b2e, 0.0);
        push(&mut s, [-14.8, 3.1, 4.9], [0.65, 0.65, 0.65], 0xf0a04b, 1.8);

        // 示范锻坊主体：板岩基座、木梁墙体、坡屋顶与烟囱。
        push(&mut s, [2.0, 5.4, -1.5], [7.6, 1.2, 6.0], 0x2f3a44, 0.0);
        push(&mut s, [2.0, 7.2, -1.5], [6.8, 2.6, 5.2], 0x5c4738, 0.0);
        push(&mut s, [2.0, 9.0, -1.5], [7.8, 1.1, 6.2], 0x28343e, 0.0);
        push(&mut s, [2.0, 9.8, -1.5], [5.8, 0.8, 4.4], 0x33414d, 0.0);
        // 高炉烟囱与炉口暖铜辉光。
        push(&mut s, [5.0, 8.8, -3.2], [1.6, 7.2, 1.6], 0x252f37, 0.0);
        push(&mut s, [5.0, 12.6, -3.2], [1.9, 0.5, 1.9], 0x3a4752, 0.0);
        push(&mut s, [5.0, 12.9, -3.2], [1.0, 0.35, 1.0], 0xe48b3c, 1.6);
        // 工坊门窗暖光与室外锻铜炉膛。
        push(&mut s, [0.4, 6.8, 1.15], [1.4, 1.4, 0.25], 0xffb35c, 2.0);
        push(&mut s, [3.4, 7.0, 1.15], [1.2, 1.0, 0.25], 0xf59d45, 1.8);
        push(&mut s, [-1.6, 5.8, 1.2], [1.8, 1.6, 1.8], 0x2c3640, 0.0);
        push(&mut s, [-1.6, 6.2, 2.15], [0.9, 0.7, 0.2], 0xff9436, 2.2);

        // 海岸信号灯塔与顶部旋转晶灯底座。
        push(&mut s, [-5.6, 7.6, 3.6], [2.2, 8.0, 2.2], 0x3a4650, 0.0);
        push(&mut s, [-5.6, 11.9, 3.6], [2.6, 0.6, 2.6], 0x232d36, 0.0);
        push(&mut s, [-5.6, 12.8, 3.6], [1.4, 1.3, 1.4], 0xffe09e, 2.2);
        push(&mut s, [-5.6, 13.7, 3.6], [2.2, 0.5, 2.2], 0x26313a, 0.0);

        // 几株冷色调海岬松树剪影。
        for (tx, ty, tz) in [
            (7.4, 5.2, 2.4),
            (8.6, 4.8, -3.4),
            (-2.4, 5.0, -5.2),
            (-8.2, 4.2, 6.4),
        ] {
            push(&mut s, [tx, ty + 1.0, tz], [0.55, 2.2, 0.55], 0x4a382b, 0.0);
            push(&mut s, [tx, ty + 2.8, tz], [2.2, 1.8, 2.2], 0x27453a, 0.0);
            push(&mut s, [tx, ty + 4.1, tz], [1.4, 1.3, 1.4], 0x2f5345, 0.0);
        }

        Self {
            structures: Arc::from(s),
        }
    }

    /// 计算第 `seconds` 秒平滑水平慢镜巡航的镜头位置与朝向。
    pub(super) fn camera_at(&self, seconds: f32) -> (Vec3, Vec3) {
        let angle = 0.55 + seconds * 0.045;
        let radius = 26.5;
        let eye = Vec3::new(
            angle.sin() * radius,
            12.4 + (seconds * 0.12).sin() * 0.65,
            angle.cos() * radius,
        );
        // 画面主体偏向右侧 65% 画幅，避开左侧磨砂导览栏。
        let focus = Vec3::new(-2.8, 6.4, -0.5);
        (eye, (focus - eye).normalize())
    }

    /// 生成轻量动态点缀（烟囱缓慢上升的暖铜火星与灯塔漂浮微粒）。
    pub(super) fn moving_at(&self, seconds: f32) -> Vec<Cube> {
        let mut out = Vec::with_capacity(6);
        for i in 0..4 {
            let phase = (seconds * 0.35 + i as f32 * 0.25).fract();
            let sway = (seconds * 1.1 + i as f32 * 1.7).sin() * 0.45;
            out.push(Cube {
                center: [
                    5.0 + f64::from(sway),
                    13.2 + f64::from(phase) * 4.5,
                    -3.2 + f64::from((seconds * 0.8 + i as f32).cos() * 0.35),
                ],
                size: [0.32, 0.32, 0.32],
                color: 0xffa64d,
                glow: 1.9 * (1.0 - phase),
            });
        }
        out
    }
}

/// 标题背景天空一天的长度，秒。
const DAY_SECONDS: f32 = 600.;

impl super::TitleScene {
    /// 按当前背景模式组装 3D 帧并提交渲染。
    pub(super) fn render_background_frame(
        &mut self,
        bg_mode: TitleBackgroundMode,
        seconds: f32,
        ctx: &egui::Context,
        full: egui::FullOutput,
    ) -> Result<(), String> {
        let structures = Arc::clone(&self.cruise.structures);
        let moving;
        let frame = match bg_mode {
            TitleBackgroundMode::WorldBackdrop(backdrop) => {
                self.shell.gpu.set_time_of_day(0.3 + seconds / DAY_SECONDS);
                mw_scene::scene::Frame {
                    eye: backdrop.eye,
                    forward: backdrop.forward_at(seconds),
                    up: Vec3::Y,
                    seconds,
                    landscape: &[],
                    structures: &[],
                    revision: 1,
                    moving: &[],
                    fov: 0.,
                    far: 0.,
                }
            }
            TitleBackgroundMode::LiveCruise3D => {
                self.shell
                    .gpu
                    .set_time_of_day(CRUISE_TIME_OF_DAY + (seconds * 0.02).sin() * 0.015);
                let (eye, forward) = self.cruise.camera_at(seconds);
                moving = self.cruise.moving_at(seconds);
                mw_scene::scene::Frame {
                    eye: eye.into(),
                    forward,
                    up: Vec3::Y,
                    seconds,
                    landscape: &[],
                    structures: &structures,
                    revision: CRUISE_REVISION,
                    moving: &moving,
                    fov: 56.,
                    far: 180.,
                }
            }
            TitleBackgroundMode::StaticFallback => {
                self.shell.gpu.set_time_of_day(CRUISE_TIME_OF_DAY);
                mw_scene::scene::Frame {
                    eye: super::super::backdrop::DEFAULT_EYE,
                    forward: Vec3::new(0., super::super::backdrop::DEFAULT_PITCH, 1.),
                    up: Vec3::Y,
                    seconds: 0.,
                    landscape: &[],
                    structures: &[],
                    revision: 1,
                    moving: &[],
                    fov: 0.,
                    far: 0.,
                }
            }
        };
        self.draw_frame(&frame, ctx, full)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_cruise_for_medium_high_wide_and_fallback_for_low_compact_or_reduced_motion() {
        let mut s = Settings {
            shaders: ShaderTier::Medium,
            ..Settings::default()
        };
        assert_eq!(
            select_background_mode(None, &s, (1280.0, 800.0), false),
            TitleBackgroundMode::LiveCruise3D
        );
        s.shaders = ShaderTier::Low;
        assert_eq!(
            select_background_mode(None, &s, (1280.0, 800.0), false),
            TitleBackgroundMode::StaticFallback
        );
        s.shaders = ShaderTier::High;
        assert_eq!(
            select_background_mode(None, &s, (640.0, 360.0), false),
            TitleBackgroundMode::StaticFallback
        );
        assert_eq!(
            select_background_mode(None, &s, (1280.0, 800.0), true),
            TitleBackgroundMode::StaticFallback
        );
        s.accessibility.reduced_motion = true;
        assert_eq!(
            select_background_mode(None, &s, (1280.0, 800.0), false),
            TitleBackgroundMode::StaticFallback
        );
        let world_bg = TitleBackdrop {
            eye: glam::DVec3::new(0.5, 70.0, 0.5),
            yaw: 0.0,
            pitch: -0.18,
        };
        assert_eq!(
            select_background_mode(Some(world_bg), &s, (640.0, 360.0), true),
            TitleBackgroundMode::WorldBackdrop(world_bg)
        );
    }

    #[test]
    fn cruise_scene_builds_valid_geometry_and_finite_camera() {
        let scene = CruiseScene::new();
        assert!(scene.structures.len() >= 20);
        let (eye, fwd) = scene.camera_at(12.5);
        assert!(eye.is_finite() && fwd.is_finite());
        assert!((fwd.length() - 1.0).abs() < 1e-4);
        assert!(!scene.moving_at(3.0).is_empty());
    }
}
