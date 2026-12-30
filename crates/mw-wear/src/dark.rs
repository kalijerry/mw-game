//! 黑暗度档位、环境最低亮度、光衰减、敌对生成阈值与显示亮度规则。
use crate::{WearError, WearState};
use serde::{Deserialize, Serialize};
/// 世界黑暗度档位，按从亮到暗排序。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Darkness {
    /// 标准亮度，室外与洞穴保留基础环境光。
    Standard,
    /// 昏暗亮度，室外保留较弱环境光，洞穴无最低环境光。
    Dim,
    /// 漆黑亮度，室外与洞穴均无最低环境光。
    Black,
}
impl WearState for Darkness {}
/// 特定黑暗度档位下的最低环境亮度。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ambient {
    /// 室外最低环境亮度。
    pub outdoors: u8,
    /// 洞穴最低环境亮度。
    pub caves: u8,
}
/// 返回指定黑暗度档位对应的室外与洞穴最低环境亮度。
pub fn min_ambient(d: Darkness) -> Ambient {
    let (outdoors, caves) = match d {
        Darkness::Standard => (4, 2),
        Darkness::Dim => (2, 0),
        Darkness::Black => (0, 0),
    };
    Ambient { outdoors, caves }
}
/// 调整黑暗度档位；只允许保持或调暗，调亮则返回 [`WearError::OnlyLower`]。
pub fn set_darkness(cur: Darkness, want: Darkness) -> Result<Darkness, WearError> {
    if want < cur {
        return Err(WearError::OnlyLower);
    }
    Ok(want)
}
/// 计算光源亮度（封顶 `15`）按给定距离 `dist` 线性衰减后的亮度，最低为 `0`。
pub fn light_at(source: u8, dist: u32) -> u8 {
    u32::from(source.min(15)).saturating_sub(dist) as u8
}
/// 允许敌对单位生成的最高亮度阈值（含）。
pub const SPAWN_MAX_LIGHT: u8 = 3;
/// 根据方块光照与天空环境光判断当前位置是否允许敌对单位生成。
pub fn hostile_may_spawn(block_light: u8, ambient_sky: u8) -> bool {
    block_light.max(ambient_sky) <= SPAWN_MAX_LIGHT
}
/// 计算客户端显示亮度；开启夜视时下限抬升至 `8`，结果钳制在 `15` 以内。
pub fn display_light(real: u8, night_vision: bool) -> u8 {
    real.clamp(if night_vision { 8 } else { 0 }, 15)
}
