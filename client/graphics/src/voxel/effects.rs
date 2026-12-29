//! 低档和高档光影的效果开关：每项效果一位，经 `Globals.fog.w` 传给着色器。
//! 着色器一侧的同名常量在 `shaders/frame.wgsl`。

/// 要开的效果。用于逐项量开销，和以后在设置里单独关闭。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effects(u32);

impl Effects {
    /// 晨昏的晚霞。
    pub const SKY: Self = Self(1);
    /// 云。
    pub const CLOUDS: Self = Self(2);
    /// 近处的太阳阴影。
    pub const SHADOW: Self = Self(4);
    /// 灯火的暖色光和发光方块的亮度。
    pub const LAMP: Self = Self(8);
    /// 水面反射天空。
    pub const WATER: Self = Self(16);
    /// 树叶和草透光。
    pub const LEAVES: Self = Self(32);
    /// 空气里的光柱，低档以上才有。
    pub const SHAFTS: Self = Self(64);
    /// 亮处向外的光晕，低档以上才有。
    pub const BLOOM: Self = Self(128);
    /// 按画面亮度慢慢调整的曝光，低档以上才有。
    pub const EXPOSURE: Self = Self(256);
    /// 下雨时的雨丝和水花，各档都有。
    pub const RAIN: Self = Self(512);
    /// 材质图的凹凸，标准档以上才有。
    pub const RELIEF: Self = Self(1024);
    /// 全部常规效果打开，默认值。分段光束与天际融合雾效按需显式开启。
    pub const ALL: Self = Self(2047);
    const SPLIT_BEAM: Self = Self(2048);
    /// 天际融合雾效：将天空背景色自然混入地形视距边缘雾气。
    pub const IMPROVED_FOG: Self = Self(4096);

    /// 打开 `other` 里的效果。
    #[must_use]
    pub fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// 关掉 `other` 里的效果。
    #[must_use]
    pub fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    pub(crate) fn has(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl super::VoxelRenderer {
    /// 切换天际融合雾效：开启后地形视距边缘雾气按视线方向融合天空背景色。
    pub fn set_improved_fog(&mut self, enabled: bool) {
        self.effects = if enabled {
            self.effects.with(Effects::IMPROVED_FOG)
        } else {
            self.effects.without(Effects::IMPROVED_FOG)
        };
    }

    /// 当前是否开启天际融合雾效。
    pub fn improved_fog(&self) -> bool {
        self.effects.has(Effects::IMPROVED_FOG)
    }

    /// 仅供静态场景对照。高和最高档侧看聚光灯时，分近、远两段查询方块遮挡。
    /// 默认关闭。调用方应同步写入沿途的区块（含空气），存在独立结构或运动模型时自动退回。
    pub fn set_split_beam_occlusion(&mut self, enabled: bool) {
        self.split_beam_occlusion = enabled;
    }

    /// 单精度浮点能准确表示 24 位以内的整数，开关不能超过 24 项。
    pub(super) fn packed_effects(&self, extra_cubes: bool) -> f32 {
        let mut bits = self.effects.0;
        // 独立结构、玩家和运动模型可能写入主视图深度，却没有写入灯到雾之间的体素网格。
        if self.split_beam_occlusion
            && !extra_cubes
            && self.spaces.all.is_empty()
            && !self.dynamic.has_draw()
            && !self.unseen.has_draw()
            && !self.creatures.has_draw()
            && !self.parts.casts()
            && self.parts.draws() == 0
        {
            bits |= Effects::SPLIT_BEAM.0;
        }
        debug_assert!(bits < 1 << 24);
        bits as f32
    }
}

impl Default for Effects {
    fn default() -> Self {
        Self::ALL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_match_the_shader_constants() {
        let source = include_str!("shaders/frame.wgsl");
        for (name, e) in [
            ("SKY", Effects::SKY),
            ("CLOUDS", Effects::CLOUDS),
            ("SHADOW", Effects::SHADOW),
            ("LAMP", Effects::LAMP),
            ("WATER", Effects::WATER),
            ("LEAVES", Effects::LEAVES),
            ("SHAFTS", Effects::SHAFTS),
            ("BLOOM", Effects::BLOOM),
            ("EXPOSURE", Effects::EXPOSURE),
            ("RAIN", Effects::RAIN),
            ("RELIEF", Effects::RELIEF),
            ("IMPROVED_FOG", Effects::IMPROVED_FOG),
        ] {
            let line = format!("const FX_{name} = {}u;", e.0);
            assert!(source.contains(&line), "{line}");
            if e == Effects::IMPROVED_FOG {
                assert!(!Effects::ALL.has(e) && Effects::ALL.with(e).has(e));
            } else {
                assert!(Effects::ALL.has(e) && !Effects::ALL.without(e).has(e));
            }
        }
    }
}
