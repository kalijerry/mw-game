//! 确定性雷暴与湖面闪电动态天气事件。
//!
//! 仅依赖整数游戏毫秒、世界种子与玩家所在基准坐标，保证单机与联机在同一时刻看到一致的闪电位置、
//! 闪光强度包络与雷声延迟提示。

use mw_world::Coord;

/// 雷声传播近似速度（格/秒）。
const SOUND_SPEED: f64 = 340.0;
/// 单次闪电可见闪光持续毫秒。
const FLASH_MS: u64 = 450;

/// 雷暴天气配置。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StormConfig {
    /// 天气是否处于雷暴态。
    pub active: bool,
    /// 两次雷击的固定周期（毫秒）。
    pub interval_ms: u64,
    /// 围绕中心点水平分布半径（格）。
    pub radius: Coord,
    /// 默认水面/湖面高度（格）。
    pub water_y: Coord,
}

impl Default for StormConfig {
    fn default() -> Self {
        Self {
            active: false,
            interval_ms: 8_000,
            radius: 96,
            water_y: 64,
        }
    }
}

/// 单次雷击事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightningStrike {
    /// 周期序号（同一周期内稳定唯一）。
    pub strike_index: u64,
    /// 雷击世界坐标（64 位 `Coord`）。
    pub target: [Coord; 3],
    /// 触发的游戏毫秒时刻。
    pub start_ms: u64,
    /// 相对于聆听者的雷声延迟（毫秒）。
    pub thunder_delay_ms: u64,
}

/// 当前时刻的雷电光照采样。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightningSample {
    /// 活跃雷击信息（若超出闪光包络则为 `None`）。
    pub strike: Option<LightningStrike>,
    /// 环境闪白光照增量（`0.0..=1.0`）。
    pub flash_intensity: f32,
}

/// 在给定游戏时刻采样雷暴闪电状态。
#[must_use]
pub fn sample_lightning_at(
    time_ms: u64,
    world_seed: u64,
    listener: [Coord; 3],
    cfg: StormConfig,
) -> LightningSample {
    if !cfg.active || cfg.interval_ms == 0 || cfg.radius <= 0 {
        return LightningSample {
            strike: None,
            flash_intensity: 0.0,
        };
    }
    let idx = time_ms / cfg.interval_ms;
    let start_ms = idx * cfg.interval_ms;
    let elapsed = time_ms.saturating_sub(start_ms);
    if elapsed >= FLASH_MS {
        return LightningSample {
            strike: None,
            flash_intensity: 0.0,
        };
    }

    let h1 = mix64(world_seed ^ idx.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let h2 = mix64(h1 ^ 0xbf58_476d_1ce4_e5b9);
    let span = (cfg.radius as u64).saturating_mul(2).saturating_add(1);
    let dx = (h1 % span) as i64 - cfg.radius;
    let dz = (h2 % span) as i64 - cfg.radius;
    let target = [
        listener[0].saturating_add(dx),
        cfg.water_y,
        listener[2].saturating_add(dz),
    ];

    let dist = ((dx as f64) * (dx as f64) + (dz as f64) * (dz as f64)).sqrt();
    let thunder_delay_ms = ((dist / SOUND_SPEED) * 1000.0).round() as u64;
    let t = elapsed as f32 / FLASH_MS as f32;
    // 主闪 + 短暂二次回闪。
    let primary = (1.0 - t).powi(3);
    let secondary = if (0.28..0.42).contains(&t) { 0.45 } else { 0.0 };
    let flash_intensity = (primary + secondary).clamp(0.0, 1.0);

    LightningSample {
        strike: Some(LightningStrike {
            strike_index: idx,
            target,
            start_ms,
            thunder_delay_ms,
        }),
        flash_intensity,
    }
}

fn mix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storm_is_deterministic_and_bounds_flash() {
        let cfg = StormConfig {
            active: true,
            interval_ms: 5000,
            radius: 64,
            water_y: 62,
        };
        let a = sample_lightning_at(10_050, 12345, [100, 65, -40], cfg);
        let b = sample_lightning_at(10_050, 12345, [100, 65, -40], cfg);
        assert_eq!(a, b);
        assert!(a.strike.is_some());
        assert!(a.flash_intensity > 0.0 && a.flash_intensity <= 1.0);
        assert_eq!(a.strike.unwrap().target[1], 62);

        let quiet = sample_lightning_at(11_000, 12345, [100, 65, -40], cfg);
        assert!(quiet.strike.is_none());
        assert_eq!(quiet.flash_intensity, 0.0);
    }
}
