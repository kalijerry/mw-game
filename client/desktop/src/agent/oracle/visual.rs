//! 旁路视觉异常检测器：黑屏、单色帧、世界推进但画面定格与突发闪烁。

use mw_playtest::{AnomalyKind, OracleEvent, Severity};
use serde_json::{json, Value};

/// 视觉检测阈值配置。
#[derive(Clone, Debug)]
pub struct VisualConfig {
    /// 判定黑屏的平均亮度上限（0..=255）。
    pub black_luma_max: f64,
    /// 判定单色/平坦帧的 RGB 最大标准差上限（0..=255）。
    pub solid_spread_max: f64,
    /// 连续多少帧满足黑屏/单色后触发告警。
    pub flat_consecutive_frames: u64,
    /// 判定定格帧的采样像素平均绝对差上限（0..=255）。
    pub frozen_diff_max: f64,
    /// 世界拍推进且画面无变化的连续帧阈值。
    pub frozen_consecutive_frames: u64,
    /// 闪烁检测单次亮度跳变阈值（0..=255）。
    pub flicker_jump_min: f64,
    /// 闪烁检测所需的连续反转次数（如暗->亮->暗->亮为 2 次反转）。
    pub flicker_reversals_min: u32,
}

impl Default for VisualConfig {
    fn default() -> Self {
        Self {
            black_luma_max: 4.0,
            solid_spread_max: 1.5,
            flat_consecutive_frames: 2,
            frozen_diff_max: 0.5,
            frozen_consecutive_frames: 15,
            flicker_jump_min: 40.0,
            flicker_reversals_min: 2,
        }
    }
}

/// 待检测的一帧 RGBA 像素数据。
pub struct PixelFrame<'a> {
    /// 对应模拟拍号。
    pub sim_tick: u64,
    /// 对应渲染帧序号。
    pub frame_index: u64,
    /// 图像宽度（像素）。
    pub width: u32,
    /// 图像高度（像素）。
    pub height: u32,
    /// 紧凑排列的 RGBA8 像素缓冲。
    pub rgba: &'a [u8],
}

/// 单帧确定性采样统计指标。
#[derive(Clone, Debug, PartialEq)]
pub struct VisualMetrics {
    /// 平均亮度（0..=255）。
    pub mean_luma: f64,
    /// 三通道最大标准差（衡量平坦/单色程度）。
    pub color_spread: f64,
    /// 与上一帧采样 RGB 的平均绝对差。
    pub diff_from_prev: f64,
    /// 采样 RGB 指纹（固定参数 FNV-1a）。
    pub digest: u64,
}

mod sampling;

#[derive(Default)]
struct RunLatch {
    count: u64,
    alerted: bool,
}

impl RunLatch {
    fn step(&mut self, active: bool, limit: u64) -> Option<u64> {
        if !active {
            *self = Self::default();
            return None;
        }
        self.count = self.count.saturating_add(1);
        if !self.alerted && self.count >= limit {
            self.alerted = true;
            Some(self.count)
        } else {
            None
        }
    }
}

fn vis_event(
    seq: u64,
    f: &PixelFrame<'_>,
    kind: AnomalyKind,
    severity: Severity,
    summary: String,
    detail: Value,
) -> OracleEvent {
    OracleEvent {
        seq,
        sim_tick: f.sim_tick,
        frame_index: f.frame_index,
        kind,
        severity,
        summary,
        detail: Some(detail),
        location: None,
    }
}

/// 旁路视觉异常检测状态机。
pub struct VisualDetector {
    cfg: VisualConfig,
    prev_shape: (u32, u32, usize),
    prev_rgb: Vec<u8>,
    prev_luma: Option<f64>,
    prev_sim_tick: Option<u64>,
    last_delta: f64,
    flat: RunLatch,
    frozen: RunLatch,
    flicker: RunLatch,
}

impl Default for VisualDetector {
    fn default() -> Self {
        Self::new(VisualConfig::default())
    }
}

impl VisualDetector {
    /// 使用给定阈值配置创建视觉异常检测器。
    pub fn new(cfg: VisualConfig) -> Self {
        Self {
            cfg,
            prev_shape: (0, 0, 0),
            prev_rgb: Vec::new(),
            prev_luma: None,
            prev_sim_tick: None,
            last_delta: 0.0,
            flat: RunLatch::default(),
            frozen: RunLatch::default(),
            flicker: RunLatch::default(),
        }
    }

    /// 检测一帧 RGBA 像素并返回统计指标及新触发的视觉异常事件。
    pub fn inspect(
        &mut self,
        frame: &PixelFrame<'_>,
        next_seq: &mut impl FnMut() -> u64,
    ) -> (VisualMetrics, Vec<OracleEvent>) {
        let count = (frame.width as usize)
            .saturating_mul(frame.height as usize)
            .min(frame.rgba.len() / 4);
        let mut events = Vec::new();
        if count == 0 {
            self.prev_shape = (0, 0, 0);
            self.frozen = RunLatch::default();
            return (
                VisualMetrics {
                    mean_luma: 0.0,
                    color_spread: 0.0,
                    diff_from_prev: 0.0,
                    digest: 0,
                },
                events,
            );
        }
        let (rgb, luma, spread, digest) = sample_frame(frame.rgba, count);
        // 缓冲截短后样本数可能不变，但每段的取样位置已经改变。
        let shape = (frame.width, frame.height, count);
        let same_shape = self.prev_shape == shape;
        let diff = if same_shape && !rgb.is_empty() {
            self.prev_rgb
                .iter()
                .zip(&rgb)
                .map(|(&a, &b)| u64::from(a.abs_diff(b)))
                .sum::<u64>() as f64
                / rgb.len() as f64
        } else {
            255.0
        };
        let is_black = luma <= self.cfg.black_luma_max && spread <= self.cfg.solid_spread_max;
        let is_solid = !is_black && spread <= self.cfg.solid_spread_max;
        if let Some(n) = self
            .flat
            .step(is_black || is_solid, self.cfg.flat_consecutive_frames)
        {
            let (kind, sub, sev, msg) = if is_black {
                (
                    AnomalyKind::BlackScreen,
                    "black_screen",
                    Severity::Blocker,
                    format!("连续 {n} 帧接近全黑（亮度 {luma:.2}）"),
                )
            } else {
                (
                    AnomalyKind::Custom,
                    "solid_color",
                    Severity::Major,
                    format!("连续 {n} 帧呈单色平坦画面（离散度 {spread:.2}）"),
                )
            };
            events.push(vis_event(next_seq(), frame, kind, sev, msg, json!({"subtype": sub, "mean_luma": luma, "color_spread": spread, "consecutive_frames": n})));
        }
        if !same_shape {
            self.frozen = RunLatch::default();
        } else if self.prev_sim_tick.is_some_and(|p| frame.sim_tick > p) {
            if let Some(n) = self.frozen.step(
                diff <= self.cfg.frozen_diff_max,
                self.cfg.frozen_consecutive_frames,
            ) {
                events.push(vis_event(
                    next_seq(), frame, AnomalyKind::FrozenFrame, Severity::Major,
                    format!("世界推进但连续 {n} 帧画面几乎无变化（差值 {diff:.3}）"),
                    json!({"subtype": "frozen_frame", "diff_from_prev": diff, "consecutive_frames": n}),
                ));
            }
        }
        if let Some(prev) = self.prev_luma {
            let delta = luma - prev;
            if delta.abs() >= self.cfg.flicker_jump_min {
                let reversed = self.last_delta != 0.0 && delta * self.last_delta < 0.0;
                self.last_delta = delta;
                if reversed {
                    if let Some(n) = self
                        .flicker
                        .step(true, u64::from(self.cfg.flicker_reversals_min))
                    {
                        events.push(vis_event(
                            next_seq(),
                            frame,
                            AnomalyKind::Flicker,
                            Severity::Major,
                            format!("检测到突发亮度闪烁（反转 {n} 次）"),
                            json!({"subtype": "flicker", "reversals": n, "last_delta": delta}),
                        ));
                    }
                }
            } else {
                self.last_delta = 0.0;
                self.flicker = RunLatch::default();
            }
        }
        self.prev_shape = shape;
        self.prev_rgb = rgb;
        self.prev_luma = Some(luma);
        self.prev_sim_tick = Some(frame.sim_tick);
        (
            VisualMetrics {
                mean_luma: luma,
                color_spread: spread,
                diff_from_prev: diff,
                digest,
            },
            events,
        )
    }
}

fn sample_frame(rgba: &[u8], count: usize) -> (Vec<u8>, f64, f64, u64) {
    let indices = sampling::indices(count);
    let mut rgb = Vec::with_capacity(indices.len() * 3);
    let (mut sl, mut sr, mut sg, mut sb, mut sr2, mut sg2, mut sb2) =
        (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let (mut hash, mut n) = (0xcbf2_9ce4_8422_2325u64, 0usize);
    for idx in indices {
        let (r, g, b) = (rgba[idx * 4], rgba[idx * 4 + 1], rgba[idx * 4 + 2]);
        for byte in [r, g, b] {
            rgb.push(byte);
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
        let (rf, gf, bf) = (f64::from(r), f64::from(g), f64::from(b));
        sl += 0.2126 * rf + 0.7152 * gf + 0.0722 * bf;
        sr += rf;
        sg += gf;
        sb += bf;
        sr2 += rf * rf;
        sg2 += gf * gf;
        sb2 += bf * bf;
        n += 1;
    }
    let nf = n.max(1) as f64;
    let std = |s: f64, s2: f64| (s2 / nf - (s / nf).powi(2)).max(0.0).sqrt();
    (
        rgb,
        sl / nf,
        std(sr, sr2).max(std(sg, sg2)).max(std(sb, sb2)),
        hash,
    )
}
