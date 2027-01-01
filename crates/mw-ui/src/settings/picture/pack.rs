//! 光影包的稳定标识和各包寄存的画质选择。

use super::super::{Settings, ShaderTier};
use super::{QualityOverrides, WaterPrefs};
use serde::{Deserialize, Serialize};

/// 随游戏附带的光影包。标识写成“来源:名字”，同名不同来源互不相认。
pub const BUILTIN_PACK: &str = "builtin:standard";

/// 一个没在用的包上次的选择。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ParkedPack {
    /// 预设。
    pub preset: ShaderTier,
    /// 该光影包的天气云参数。
    pub clouds: super::CloudPrefs,
    pub lamps: super::LampPrefs,
    /// 单项覆盖。
    pub quality: QualityOverrides,
    /// 影视水面参数。
    pub water: WaterPrefs,
    /// 全局光照开关。
    pub global_light: bool,
}

impl Default for ParkedPack {
    fn default() -> Self {
        Self {
            preset: ShaderTier::default(),
            clouds: Default::default(),
            lamps: Default::default(),
            quality: QualityOverrides::new(),
            water: WaterPrefs::default(),
            global_light: true,
        }
    }
}

impl Settings {
    /// 换包：当前选择寄存起来，目标包有记录就取出，没有就沿用当前预设、不带覆盖。
    /// 包缺失时照样记着选它，运行时的回退不写回这里。
    pub fn select_pack(&mut self, key: &str) {
        if key == self.shader_pack || key.is_empty() {
            return;
        }
        let next = self.parked_packs.remove(key).unwrap_or(ParkedPack {
            preset: self.shaders,
            ..ParkedPack::default()
        });
        let previous = ParkedPack {
            clouds: std::mem::replace(&mut self.clouds, next.clouds),
            lamps: std::mem::replace(&mut self.lamps, next.lamps),
            preset: self.shaders,
            water: std::mem::replace(&mut self.water, next.water),
            quality: std::mem::replace(&mut self.quality, next.quality),
            global_light: std::mem::replace(&mut self.global_light, next.global_light),
        };
        let old = std::mem::replace(&mut self.shader_pack, key.to_owned());
        self.parked_packs.insert(old, previous);
        self.shaders = next.preset;
        self.upscale.needs_smoothing = next.preset.needs_smoothing();
    }
}
