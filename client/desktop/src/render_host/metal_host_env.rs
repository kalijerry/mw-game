//! `MetalHost` 的环境视觉特效桥接：天气过渡/云雨雪覆盖、水下/熔岩浸没与残留清理。
//!
//! 从 `metal_host.rs` 拆出，保持公共宿主适配文件精简（`<= 300` 行）。

use glam::DVec3;
use mw_metal::{Renderer, SubmergedState, WeatherState};
use mw_play::VoxelGame;
use mw_scene::voxel::submerged::Submerged;

/// 将 `RenderOrigin` 区块原点折叠到 `[0, 32)` 供 `RainCover` 模 32 索引对齐。
pub(super) fn origin_mod32(blocks: [i64; 2]) -> [f32; 2] {
    [
        blocks[0].rem_euclid(32) as f32,
        blocks[1].rem_euclid(32) as f32,
    ]
}

/// 将 `mw_scene` 水下/熔岩查询结果映射为 `mw_metal::SubmergedState`。
pub(super) fn map_submerged(over: Option<Submerged>, eye_y: f32, in_lava: bool) -> SubmergedState {
    if in_lava {
        return SubmergedState {
            surface_y: eye_y,
            sky: 0.0,
            lamp: 1.0,
            underwater: false,
            in_lava: true,
        };
    }
    match over {
        Some(sub) if eye_y < sub.surface => SubmergedState {
            surface_y: sub.surface,
            sky: sub.sky,
            lamp: sub.lamp,
            underwater: true,
            in_lava: false,
        },
        _ => SubmergedState::default(),
    }
}

/// 推进天气过渡、同步天空覆盖色、云钟及 `RainCover` 高度/雪位图到 Metal 渲染器。
pub(super) fn update_weather(
    renderer: &mut Renderer,
    weather: &mut crate::voxel_view::WeatherView,
    game: &VoxelGame,
    eye: DVec3,
    dt: f32,
) {
    let step = weather.step(game, eye, dt);
    let state = WeatherState {
        gloom: step.now.gloom,
        rain: step.rain,
        storm: step.now.storm,
        wet: step.now.wet,
        overcast: step.sky.overcast,
        cloud_clock: step.cloud_clock as f32,
        wind: [0.06 + step.now.storm * 0.14, 0.03 + step.now.storm * 0.08],
        force_snow: false,
        origin_mod32: origin_mod32(renderer.render_origin().blocks()),
    };
    renderer.set_sky_override(Some(step.sky));
    renderer.set_weather(state);
    if step.rain > 0.0 {
        let cover = weather.cover();
        renderer.set_rain_cover(cover.heights(), cover.snow());
    }
}

/// 同步镜头所在处的水下或熔岩浸没状态到 Metal 渲染器。
pub(super) fn set_submerged(renderer: &mut Renderer, game: &VoxelGame, eye: DVec3) {
    let over = game.submerged_at(eye);
    let in_lava = game.head_in_lava(eye);
    renderer.set_submerged(map_submerged(over, eye.y as f32, in_lava));
}

/// 退出世界回到标题或性能测试页时清理天气与浸没残留。
pub(super) fn clear_env(renderer: &mut Renderer) {
    renderer.set_sky_override(None);
    renderer.set_weather(WeatherState::default());
    renderer.set_submerged(SubmergedState::default());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_origin_mod32_and_submerged_states() {
        assert_eq!(origin_mod32([4096, -4096]), [0.0, 0.0]);
        assert_eq!(origin_mod32([33, -1]), [1.0, 31.0]);

        let above = map_submerged(
            Some(Submerged {
                surface: 62.0,
                sky: 0.8,
                lamp: 0.1,
            }),
            63.0,
            false,
        );
        assert!(!above.is_active());

        let under = map_submerged(
            Some(Submerged {
                surface: 62.0,
                sky: 0.8,
                lamp: 0.1,
            }),
            60.5,
            false,
        );
        assert!(under.underwater && !under.in_lava);
        assert_eq!(under.surface_y, 62.0);

        let lava = map_submerged(
            Some(Submerged {
                surface: 62.0,
                sky: 0.8,
                lamp: 0.1,
            }),
            60.5,
            true,
        );
        assert!(lava.in_lava && !lava.underwater);
    }
}
