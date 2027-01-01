//! 原生 Metal 光影档位（[`Tier`]）定义与帧生成类型（跨平台纯逻辑）。

mod tracker;

#[cfg(target_os = "macos")]
pub(crate) use self::tracker::FrameGenTracker;

/// 原生 Metal 光影档位（与桌面端 `HostShaderTier` 一一对应）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tier {
    /// 基础兜底档：顶点光照、基础环境遮蔽与距离雾。
    #[default]
    Baseline,
    /// 低档：分层渲染管线入口，默认偏重帧率稳定性。
    Low,
    /// 中档：均衡的雾效与光照参数，兼容入门 Apple GPU。
    Medium,
    /// 高档：完整分层管线，推荐配合 MetalFX 时域抗锯齿/超分。
    High,
    /// 最高档：画质优先。
    Top,
    /// 影视档：独立于最高档的第六档。
    Cinema,
}

/// 单个 [`Tier`] 对应的渲染特征描述。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TierProfile {
    /// 是否属于分层光影档位（非 [`Tier::Baseline`]）。
    pub layered: bool,
    /// 是否建议默认开启时域抗锯齿/超分平滑边缘。
    pub prefers_temporal_aa: bool,
    /// 是否允许优先尝试 `MTLFXTemporalScaler`。
    pub allow_metalfx_temporal: bool,
    /// 环境遮蔽强度系数（`0.0..=1.0`）。
    pub ao_strength: f32,
    /// 阴影质量等级占位（供后续阴影子单读取）。
    pub shadow_quality: u8,
}

impl Tier {
    /// 按画质从低到高排列的全部档位。
    pub const ALL: [Self; 6] = [
        Self::Baseline,
        Self::Low,
        Self::Medium,
        Self::High,
        Self::Top,
        Self::Cinema,
    ];

    /// 是否处于分层光影档位（`Low` 及以上）。
    pub const fn is_layered(self) -> bool {
        !matches!(self, Self::Baseline)
    }

    /// 返回规范化小写名称。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Baseline => "baseline",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Top => "top",
            Self::Cinema => "cinema",
        }
    }

    /// 从配置或命令行字符串解析档位（忽略大小写，`"basic"` 视为 [`Self::Baseline`]）。
    pub fn parse_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "baseline" | "basic" => Some(Self::Baseline),
            "low" => Some(Self::Low),
            "medium" => Some(Self::Medium),
            "high" => Some(Self::High),
            "top" => Some(Self::Top),
            "cinema" => Some(Self::Cinema),
            _ => None,
        }
    }

    /// 向下一档回退；已处于 [`Self::Baseline`] 时返回 `None`。
    pub const fn step_down(self) -> Option<Self> {
        match self {
            Self::Cinema => Some(Self::Top),
            Self::Top => Some(Self::High),
            Self::High => Some(Self::Medium),
            Self::Medium => Some(Self::Low),
            Self::Low => Some(Self::Baseline),
            Self::Baseline => None,
        }
    }

    /// 返回从当前档位依次回退至 [`Self::Baseline`] 的候选列表。
    pub fn fallback_chain(self) -> Vec<Self> {
        let mut chain = vec![self];
        let mut cur = self;
        while let Some(next) = cur.step_down() {
            chain.push(next);
            cur = next;
        }
        chain
    }

    /// 返回当前档位对应的渲染特征参数。
    pub const fn profile(self) -> TierProfile {
        match self {
            Self::Baseline => TierProfile {
                layered: false,
                prefers_temporal_aa: false,
                allow_metalfx_temporal: true,
                ao_strength: 0.65,
                shadow_quality: 0,
            },
            Self::Low => TierProfile {
                layered: true,
                prefers_temporal_aa: true,
                allow_metalfx_temporal: true,
                ao_strength: 0.75,
                shadow_quality: 1,
            },
            Self::Medium => TierProfile {
                layered: true,
                prefers_temporal_aa: true,
                allow_metalfx_temporal: true,
                ao_strength: 0.85,
                shadow_quality: 2,
            },
            Self::High => TierProfile {
                layered: true,
                prefers_temporal_aa: true,
                allow_metalfx_temporal: true,
                ao_strength: 0.95,
                shadow_quality: 3,
            },
            Self::Top | Self::Cinema => TierProfile {
                layered: true,
                prefers_temporal_aa: true,
                allow_metalfx_temporal: true,
                ao_strength: 1.0,
                shadow_quality: 4,
            },
        }
    }
}

/// 帧生成运行模式（对齐桌面端 `HostGenerationMode`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GenerationMode {
    /// 根据真实帧耗时与刷新率上限自动决定是否插帧。
    #[default]
    Auto,
    /// 暂停插帧但保留已创建的插帧器。
    Paused,
    /// 只要存在上一帧就持续尝试插帧（用于测试与对比）。
    Always,
}

/// 帧生成最近一帧的运行状态（对齐桌面端 `HostGenerationState`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GenerationState {
    /// 正在生成插帧画面。
    Running,
    /// 刚启用或等待上一帧预热。
    #[default]
    Starting,
    /// 真实帧耗时过长，暂缓插帧。
    Slow,
    /// 连续出现异常抖动，暂缓插帧。
    Struggling,
    /// 缺少可用运动信息或上一帧。
    NoMotion,
    /// 调用方显式暂停。
    Paused,
    /// 真实帧已占满目标刷新率上限。
    Full,
}

/// 累计送出的真实帧与生成帧计数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PresentedCounts {
    /// 真实渲染帧计数。
    pub real: u64,
    /// 插帧生成计数。
    pub generated: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tier_fallback_and_names_are_consistent() {
        assert_eq!(Tier::default(), Tier::Baseline);
        assert!(!Tier::Baseline.is_layered());
        assert!(Tier::Low.is_layered());
        assert!(Tier::Top.is_layered());
        assert_eq!(
            Tier::Top.fallback_chain(),
            vec![
                Tier::Top,
                Tier::High,
                Tier::Medium,
                Tier::Low,
                Tier::Baseline
            ]
        );
        for t in Tier::ALL {
            assert_eq!(Tier::parse_name(t.as_str()), Some(t));
            assert_eq!(t.profile().layered, t.is_layered());
        }
        assert_eq!(Tier::parse_name("basic"), Some(Tier::Baseline));
        assert_eq!(Tier::parse_name("unknown"), None);
    }
}
