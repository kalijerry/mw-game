//! 渲染比例、超分与插帧。界面始终按原生分辨率绘制，这里只管场景。

use super::{Field, FrameGenLive};
use serde::{Deserialize, Serialize};

/// 渲染比例的范围和步长，百分比。
const SCALE: (u8, u8, u8) = (35, 100, 5);
/// 滑块的格数：每档比例一格，最右边再加一格“自动”。
const STEPS: u8 = (SCALE.1 - SCALE.0) / SCALE.2 + 1;
/// 降低渲染比例时是否默认打开超分。
const AUTO: bool = true;

/// 启动时选择的时域超分算法。旧模型会隐式打开超分，迁移开关前需要区分它们。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", from = "serde_json::Value")]
pub enum UpscaleMethod {
    /// 默认的通用算法。
    #[default]
    General,
    /// 可选的厂商运行库。独立存盘值防止旧设置自动启用外置库。
    #[serde(rename = "xess_sr_v2")]
    XessSr,
    /// 神经采样的均衡档。
    NssMid,
    /// 旧的实验性时域模型，仅用于迁移。
    Ai,
    /// 旧的神经修正模型，仅用于迁移。
    Neural,
}

impl From<serde_json::Value> for UpscaleMethod {
    fn from(value: serde_json::Value) -> Self {
        match value.as_str() {
            Some("ai") => Self::Ai,
            Some("neural") => Self::Neural,
            Some("xess_sr_v2") => Self::XessSr,
            Some("nss_mid") => Self::NssMid,
            _ => Self::General,
        }
    }
}

impl UpscaleMethod {
    pub(crate) const CHOICES: &'static [Self] = if cfg!(target_os = "windows") {
        &[Self::General, Self::XessSr, Self::NssMid]
    } else {
        &[Self::General]
    };

    /// 设备初始化前按目标平台筛选，其他平台仍保留原始偏好。
    pub fn for_platform(self) -> Self {
        Self::CHOICES[self.index()]
    }

    pub(crate) fn index(self) -> usize {
        Self::CHOICES.iter().position(|&v| v == self).unwrap_or(0)
    }

    pub(crate) fn label(self) -> String {
        crate::i18n::tr(match self {
            Self::XessSr => "settings.val.upscale_xess",
            Self::NssMid => "settings.val.upscale_nss_mid",
            _ => "settings.val.upscale_general",
        })
    }
}

/// 场景的绘制分辨率和放大方式。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpscaleSettings {
    /// 玩家选的比例：每条边占窗口的百分比，100 为原生分辨率。`None` 是“自动”，
    /// 实际取值见 [`Self::scale`]。
    pub scale: Option<u8>,
    /// “自动”现在取多少，由客户端按窗口尺寸和光影档位填。
    #[serde(skip, default = "native")]
    pub auto_scale: u8,
    /// 现在的光影没有多重采样，锯齿要靠时域抗锯齿。改光影档位时跟着变，
    /// 启动参数指定了档位时由客户端填。
    #[serde(skip)]
    pub needs_smoothing: bool,
    /// 玩家是否打开时域超分；没选过时为 `None`，实际取值见 [`Self::temporal`]。
    pub temporal: Option<bool>,
    /// 超分的锐化强度，0 到 1。
    pub sharpness: f32,
    /// 下次启动使用的超分算法偏好。
    pub method: UpscaleMethod,
    /// 本次启动时请求的算法，可能与玩家刚选的不同。
    #[serde(skip)]
    pub startup_method: Option<UpscaleMethod>,
    /// 当前实际使用的时域算法。未启用或普通放大时为 `None`。
    #[serde(skip)]
    pub active_method: Option<UpscaleMethod>,
    /// 玩家是否打开插帧；实际取值见 [`Self::generating`]。
    pub generate: bool,
    /// 插帧此刻的状况，由客户端每帧填；不在世界里或没开时为 `None`。
    #[serde(skip)]
    pub live: Option<FrameGenLive>,
}

fn native() -> u8 {
    SCALE.1
}

impl Default for UpscaleSettings {
    fn default() -> Self {
        Self {
            scale: Some(SCALE.1),
            auto_scale: SCALE.1,
            needs_smoothing: false,
            temporal: None,
            sharpness: 0.3,
            method: UpscaleMethod::default(),
            startup_method: None,
            active_method: None,
            generate: false,
            live: None,
        }
    }
}

impl UpscaleSettings {
    /// 分组标题报告实际算法；待重启的选项只改变选中项，不改变当前状态。
    pub(crate) fn active_label(&self) -> Option<String> {
        let startup = self.startup_method?;
        let current = match (self.temporal(), self.active_method) {
            (false, _) => crate::i18n::tr("settings.val.off"),
            (true, None) => crate::i18n::tr("settings.upscale.inactive"),
            (true, Some(active)) => active.label(),
        };
        let key = if self.method.for_platform() != startup {
            "settings.upscale.pending"
        } else if self.temporal() && self.active_method.is_some_and(|m| m != startup) {
            "settings.upscale.fallback"
        } else {
            "settings.upscale.active"
        };
        Some(crate::i18n::tr_args(key, &[("method", &current)]))
    }

    /// 通用算法的锐化强度，选择外置算法时保留。
    pub fn sharpness(&self) -> f32 {
        self.sharpness
    }

    /// 实际用的渲染比例，百分比。
    pub fn scale(&self) -> u8 {
        self.scale.unwrap_or(self.auto_scale)
    }

    /// 是否用时域超分补细节。玩家没选过时，比例低于 100 就打开；
    /// 比例为 100 时它只起抗锯齿作用，光影要靠它抗锯齿时才默认打开。
    pub fn temporal(&self) -> bool {
        let lowered = AUTO && self.scale() < SCALE.1;
        self.temporal.unwrap_or(self.needs_smoothing || lowered)
    }

    /// 是否插帧。生成画面要用超分的运动信息，超分关着时不插。
    pub fn generating(&self) -> bool {
        self.generate && self.temporal()
    }

    /// 打开插帧时连超分一起打开。
    pub(super) fn toggle_generate(&mut self) {
        self.generate = !self.generating();
        if self.generate && !self.temporal() {
            self.temporal = Some(true);
        }
    }

    /// 降低了比例却没开超分，画面会发糊。
    pub(crate) fn blurry(&self) -> bool {
        self.scale() < SCALE.1 && !self.temporal()
    }

    pub(super) fn toggle(&mut self) {
        self.temporal = Some(!self.temporal());
    }

    pub(super) fn clamped(mut self) -> Self {
        // 旧模型靠固定的 50% 比例隐式开启超分。只迁移开关，沿用玩家保存的比例。
        if matches!(self.method, UpscaleMethod::Ai | UpscaleMethod::Neural) {
            self.temporal.get_or_insert(true);
            self.method = UpscaleMethod::General;
        }
        self.scale = self.scale.map(|s| s.clamp(SCALE.0, SCALE.1));
        self.sharpness = if self.sharpness.is_finite() {
            self.sharpness.clamp(0.0, 1.0)
        } else {
            Self::default().sharpness
        };
        self
    }

    /// 滑块位置；不归这里管的字段返回 `None`。
    pub(super) fn fraction(&self, f: Field) -> Option<f32> {
        match f {
            Field::RenderScale => {
                let step = self.scale.map_or(STEPS, |s| (s - SCALE.0) / SCALE.2);
                Some(f32::from(step) / f32::from(STEPS))
            }
            Field::Upscale => Some(f32::from(self.temporal())),
            Field::UpscaleMethod => {
                let last = UpscaleMethod::CHOICES.len() - 1;
                Some(self.method.index() as f32 / last.max(1) as f32)
            }
            Field::FrameGen => Some(f32::from(self.generating())),
            Field::Sharpness => Some(self.sharpness()),
            _ => None,
        }
    }

    /// 按滑块位置写入，返回字段是否归这里管。
    pub(super) fn set_fraction(&mut self, f: Field, t: f32) -> bool {
        match f {
            Field::RenderScale => {
                let step = (t * f32::from(STEPS)).round() as u8;
                self.scale = (step < STEPS).then(|| SCALE.0 + step * SCALE.2);
            }
            Field::Sharpness => self.sharpness = (t * 20.0).round() / 20.0,
            Field::UpscaleMethod => {
                let methods = UpscaleMethod::CHOICES;
                if methods.len() > 1 {
                    self.method = methods[(t * (methods.len() - 1) as f32).round() as usize];
                }
            }
            Field::Upscale | Field::FrameGen => {}
            _ => return false,
        }
        true
    }

    pub(super) fn value_text(&self, f: Field) -> Option<String> {
        match f {
            Field::RenderScale => Some(match self.scale {
                Some(scale) => format!("{scale}%"),
                None => crate::i18n::tr_args(
                    "settings.val.scale_auto",
                    &[("scale", &self.auto_scale.to_string())],
                ),
            }),
            Field::Upscale => Some(crate::i18n::tr(if self.temporal() {
                "settings.val.on"
            } else {
                "settings.val.off"
            })),
            Field::UpscaleMethod => Some(self.method.for_platform().label()),
            Field::FrameGen => Some(match (self.generating(), self.live) {
                (false, _) => crate::i18n::tr("settings.val.off"),
                (true, None) => crate::i18n::tr("settings.val.on"),
                (true, Some(live)) => live.brief(),
            }),
            Field::Sharpness => Some(format!("{}%", (self.sharpness * 100.0).round())),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
