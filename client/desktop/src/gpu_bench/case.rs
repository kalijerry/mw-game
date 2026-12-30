//! 一种要测的配置：尺寸、档位、渲染比例和单项开关，以及怎么把它装到渲染器上。

use crate::voxel_view as view;
use mw_graphics::voxel::{effects::Effects, pack::Tier};
use mw_graphics::{PassTime, Quality, Renderer, UpscaleMethod};
mod problem;

/// 关掉一项再测，和全开相减就是这一项的开销。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Toggle {
    Shadow,
    Clouds,
    Shafts,
    Glow,
    Leaves,
    Msaa,
}

impl Toggle {
    pub const ALL: [Self; 6] = [
        Self::Shadow,
        Self::Clouds,
        Self::Shafts,
        Self::Glow,
        Self::Leaves,
        Self::Msaa,
    ];

    /// 报告里的名字和说明。
    pub fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Shadow => ("no_shadow", "关阴影"),
            Self::Clouds => ("no_clouds", "关云"),
            Self::Shafts => ("no_shafts", "关光柱"),
            Self::Glow => ("no_glow", "关光晕与自动曝光"),
            Self::Leaves => ("no_leaves", "关树叶透光"),
            Self::Msaa => ("no_msaa", "关多重采样"),
        }
    }

    /// 这一档有没有这项效果；没有就不必测。
    pub fn applies(self, tier: Tier, glow: bool) -> bool {
        match self {
            // 其余各档固定单采样。
            Self::Msaa => tier == Tier::Baseline,
            Self::Glow => tier.layered() && glow,
            Self::Shafts => tier.layered(),
            Self::Shadow | Self::Clouds | Self::Leaves => tier != Tier::Baseline,
        }
    }

    fn effects(self) -> Effects {
        let without = |e| Effects::ALL.without(e);
        match self {
            Self::Shadow => without(Effects::SHADOW),
            Self::Clouds => without(Effects::CLOUDS),
            Self::Shafts => without(Effects::SHAFTS),
            Self::Glow => without(Effects::BLOOM).without(Effects::EXPOSURE),
            Self::Leaves => without(Effects::LEAVES),
            Self::Msaa => Effects::ALL,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Case {
    pub size: [u32; 2],
    pub tier: Tier,
    /// 渲染比例；小于 1 时用时域超分放大。
    pub scale: f32,
    pub glow: bool,
    pub off: Option<Toggle>,
    /// 用自研超分；比例为 100% 时只做时域抗锯齿。
    pub own: bool,
    /// 装遮挡剔除。
    pub cull: bool,
}

/// 报告里档位的名字，页面上的叫法是语言条目 `desk.perf.tier.名字`。
pub(crate) fn tier_key(tier: Tier) -> &'static str {
    match tier {
        Tier::Low => "low",
        Tier::Baseline => "basic",
        Tier::Medium => "medium",
        Tier::High => "high",
        Tier::Top => "top",
    }
}

impl Case {
    /// 低档以上，都画远景；低档和标准档没有全局光照。
    pub fn layered(&self) -> bool {
        self.tier.layered()
    }

    pub fn new(size: [u32; 2], tier: Tier, scale: f32, glow: bool) -> Self {
        Self {
            size,
            tier,
            scale,
            glow,
            off: None,
            own: false,
            cull: false,
        }
    }

    pub fn own_upscale(&self) -> Self {
        Self {
            own: true,
            ..self.clone()
        }
    }

    pub fn culled(&self) -> Self {
        Self {
            cull: true,
            ..self.clone()
        }
    }

    pub fn with(&self, off: Toggle) -> Self {
        Self {
            off: Some(off),
            ..self.clone()
        }
    }

    /// 全开的那份配置。
    pub fn base(&self) -> Self {
        Self {
            off: None,
            ..self.clone()
        }
    }

    /// 稳定的名字，两份报告按它配对。
    pub fn key(&self) -> String {
        let tier = tier_key(self.tier);
        let mut key = format!("{}x{}/{tier}", self.size[0], self.size[1]);
        if self.glow {
            key += "+glow";
        }
        if self.scale < 1. || self.own {
            key += &format!("/{:.0}%", self.scale * 100.);
        }
        if self.own {
            key += "/own";
        }
        if self.cull {
            key += "/cull";
        }
        if let Some(off) = self.off {
            key += "/";
            key += off.names().0;
        }
        key
    }

    /// 与渲染器的 targets::scaled 一致，按单精度四舍五入。
    fn render_size(&self) -> [u32; 2] {
        self.size
            .map(|v| ((v as f32 * self.scale).round() as u32).clamp(v.min(2), v))
    }

    /// 实际绘制的像素数。
    pub fn pixels(&self) -> f64 {
        self.render_size().into_iter().map(f64::from).product()
    }

    fn quality(&self) -> Quality {
        Quality {
            scale: self.scale,
            temporal: self.scale < 1. || self.own,
            method: if self.own {
                UpscaleMethod::Own
            } else {
                UpscaleMethod::General
            },
            ..Quality::default()
        }
    }

    /// 普通拉伸或换算法都不能算作指定配置的成绩。
    fn mismatch(&self, method: Option<UpscaleMethod>) -> Option<&'static str> {
        let q = self.quality();
        if method == q.temporal.then_some(q.method) {
            return None;
        }
        Some(match method {
            None => "时域超分或抗锯齿未启用",
            Some(UpscaleMethod::Own) => "实际用的是自研超分",
            Some(_) => "实际超分方式与请求不符",
        })
    }

    /// 基准世界有远景。附加通道安装失败时档位名不变，有分段计时便能核对。
    fn missing_effect(&self, passes: &[PassTime]) -> Option<&'static str> {
        if !self.layered() || passes.is_empty() {
            return None;
        }
        // 低档和标准档不算全局光照。
        if !matches!(self.tier, Tier::Low | Tier::Medium)
            && !passes.iter().any(|p| p.name == mw_radiance::ID)
        {
            return Some("没有全局光照通道");
        }
        if !passes.iter().any(|p| p.name == mw_horizon::ID) {
            return Some("没有远景通道");
        }
        None
    }
}

#[cfg(test)]
mod tests;
