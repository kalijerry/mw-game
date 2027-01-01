//! 高和最高是同一套分层画法，差在细致程度；低和中两列也是单项画质调到低、中时取的数值。
//! 轻量画法（低档和标准档）只用其中的 `cloud_shrink`。取样次数在 `shaders/top/steps_*.wgsl`，
//! 贴图大小和射线数在这里。加新的可调项时，最高档的值要保持画面不变。
use super::pack::Tier;
use crate::grid::Tracing;

/// 一档的贴图大小和射线数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Detail {
    /// 云图比绘制尺寸缩小几倍。
    pub cloud_shrink: u32,
    /// 水面倒影的画面每边是场景的几分之几（放宽视野之前）。0 不画，水面只映天空。
    pub planar: f32,
    /// 倒影和灯光遮挡在体素网格里怎么走。
    pub tracing: Tracing,
}

impl Tier {
    /// 每帧允许向空气投光的局部聚光灯数。轻量画法没有可见光束。
    pub(super) fn beam_limit(self) -> usize {
        match self {
            Self::Baseline | Self::Low | Self::Medium => 0,
            Self::High => 3,
            Self::Top | Self::Cinema => 4,
        }
    }

    /// 冰和玻璃在画面里找不找倒影，与 `shaders/top/steps_*.wgsl` 的 `ICE_STEPS`、`GLASS_STEPS` 一致。
    pub(super) fn seeks_in_clear(self) -> bool {
        matches!(self, Self::High | Self::Top | Self::Cinema)
    }

    /// 这一档画多细。除了 `cloud_shrink`，只有分层画法用得上。
    pub fn detail(self) -> Detail {
        let top = Detail {
            cloud_shrink: 2,
            planar: 0.6,
            tracing: Tracing::default(),
        };
        match self {
            Self::Top | Self::Cinema => top,
            Self::Low => Detail {
                cloud_shrink: 5,
                planar: 0.,
                tracing: Tracing::OFF,
            },
            Self::Medium => Detail {
                cloud_shrink: 4,
                planar: 0.3,
                tracing: Tracing::OFF,
            },
            _ => Detail {
                cloud_shrink: 3,
                planar: 0.4,
                tracing: Tracing {
                    steps: 64,
                    rays: 1,
                    lamps: 2,
                    ..top.tracing
                },
            },
        }
    }
}
