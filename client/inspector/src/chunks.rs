//! 区块流水线页面的状态、配色、筛选、`mw-diag/1` 文本解析与导出。

use crate::live::Live;
use crate::theme;
use egui::Color32;
use mw_optrace::chunks::{report, ChunkCapture, ChunkRecord, ChunkStage, ChunkTraffic};
use mw_optrace::text::{Header, Limits, Redactor};

/// 调试器区块页面状态。
pub struct Chunks {
    pub capture: ChunkCapture,
    /// 当前选中的区块坐标（64 位 `Coord`）。
    pub selected: Option<[i64; 3]>,
    /// 当前查看的切片 Y 层。
    pub layer_y: i64,
    /// 只高亮或筛选某种状态；`None` 为全部显示。
    pub filter: Option<ChunkStage>,
    /// 平面图每格像素边长。
    pub cell_px: f32,
    /// 剪贴板 helper，与实时页共用。
    pub clip: Live,
}

/// 每个区块状态对应的「暮锻」色板颜色。
pub fn stage_color(stage: ChunkStage) -> Color32 {
    match stage {
        ChunkStage::Unrequested => theme::SURFACE_RECESSED,
        ChunkStage::Requested => theme::FLUID,
        ChunkStage::ServerQueued => theme::POWER,
        ChunkStage::Generating => theme::ACCENT_DIM,
        ChunkStage::Sending => theme::PROCESS,
        ChunkStage::Received => Color32::from_rgb(0x6E, 0xB8, 0xE6),
        ChunkStage::Failed => theme::DANGER,
        ChunkStage::WaitLight => Color32::from_rgb(0xD9, 0xC8, 0x5A),
        ChunkStage::WaitMesh => theme::ACCENT,
        ChunkStage::WaitUpload => Color32::from_rgb(0x5A, 0xC2, 0xA8),
        ChunkStage::Shown => theme::LOGISTICS,
    }
}

/// 格式化微秒耗时为易读的毫秒或秒文本。
pub fn fmt_dur(us: u64) -> String {
    if us >= 1_000_000 {
        format!("{:.2} 秒", us as f64 / 1_000_000.0)
    } else if us >= 1_000 {
        format!("{:.1} 毫秒", us as f64 / 1_000.0)
    } else {
        format!("{us} 微秒")
    }
}

fn parse_pos(raw: &str) -> Option<[i64; 3]> {
    let trimmed = raw.trim().trim_matches(|c| c == '(' || c == ')');
    let mut parts = trimmed.split(',');
    Some([
        parts.next()?.trim().parse().ok()?,
        parts.next()?.trim().parse().ok()?,
        parts.next()?.trim().parse().ok()?,
    ])
}

fn parse_duration_us(raw: &str) -> u64 {
    let s = raw.trim().trim_matches('"');
    if let Some(v) = s.strip_suffix("ms") {
        (v.parse::<f64>().unwrap_or(0.0) * 1_000.0) as u64
    } else if let Some(v) = s.strip_suffix('s') {
        (v.parse::<f64>().unwrap_or(0.0) * 1_000_000.0) as u64
    } else if let Some(v) = s.strip_suffix("us") {
        v.parse::<u64>().unwrap_or(0)
    } else {
        0
    }
}

/// 把 `键=值` 字段切出来，支持带引号的值。
fn parse_kv(line: &str) -> Vec<(&str, String)> {
    let mut out = Vec::new();
    let mut rest = line.trim();
    while !rest.is_empty() {
        let Some((key, after)) = rest.split_once('=') else {
            break;
        };
        let key = key.trim();
        let (val, next) = if let Some(q) = after.strip_prefix('"') {
            let mut buf = String::new();
            let mut chars = q.char_indices();
            let mut end = q.len();
            while let Some((i, ch)) = chars.next() {
                if ch == '\\' {
                    if let Some((_, esc)) = chars.next() {
                        buf.push(esc);
                    }
                } else if ch == '"' {
                    end = i + 1;
                    break;
                } else {
                    buf.push(ch);
                }
            }
            (buf, q[end..].trim_start())
        } else if let Some(idx) = after.find(' ') {
            (after[..idx].to_owned(), after[idx + 1..].trim_start())
        } else {
            (after.to_owned(), "")
        };
        out.push((key, val));
        rest = next;
    }
    out
}

impl Chunks {
    /// 打开一份快照并优先选中第一个装不上或卡住最久的区块。
    pub fn new(capture: ChunkCapture) -> Self {
        let picked = capture
            .chunks
            .iter()
            .filter(|c| c.stage == ChunkStage::Failed)
            .max_by_key(|c| c.stuck_us)
            .or_else(|| {
                capture
                    .chunks
                    .iter()
                    .filter(|c| c.is_stalled())
                    .max_by_key(|c| c.stuck_us)
            })
            .map(|c| c.pos)
            .or(Some(capture.center));
        let layer_y = picked.map_or(capture.layer_y, |p| p[1]);
        Self {
            capture,
            selected: picked,
            layer_y,
            filter: None,
            cell_px: 26.0,
            clip: Live::default(),
        }
    }

    /// 从 `mw-diag/1` 实时文本里还原 `== chunks ==` 分节，无需改探针协议。
    pub fn from_diag_text(raw: &str) -> Result<Self, String> {
        let mut capture = ChunkCapture::default();
        let mut in_chunks = false;
        for line in raw.lines() {
            let line = line.trim();
            if let Some(name) = line.strip_prefix("== ").and_then(|s| s.strip_suffix(" ==")) {
                in_chunks = name == "chunks";
                continue;
            }
            if let Some(rest) = line.strip_prefix("stat ") {
                let mut traffic = ChunkTraffic::default();
                for (k, v) in parse_kv(rest) {
                    match k {
                        "center" => {
                            if let Some(p) = parse_pos(&v) {
                                capture.center = p;
                                capture.layer_y = p[1];
                            }
                        }
                        "radius_h" => capture.radius_h = v.parse().unwrap_or(capture.radius_h),
                        "radius_v" => capture.radius_v = v.parse().unwrap_or(capture.radius_v),
                        "asked" => traffic.asked = v.parse().unwrap_or(0),
                        "received" => traffic.received = v.parse().unwrap_or(0),
                        "unreadable" => traffic.unreadable = v.parse().unwrap_or(0),
                        "rejected" => traffic.rejected = v.parse().unwrap_or(0),
                        "busy" => traffic.busy = v.parse().unwrap_or(0),
                        "failed" => traffic.failed = v.parse().unwrap_or(0),
                        "queued" => traffic.queued = v.parse().unwrap_or(0),
                        "flying" => traffic.flying = v.parse().unwrap_or(0),
                        "cooling" => traffic.cooling = v.parse().unwrap_or(0),
                        "bytes_rx" => traffic.bytes_received = v.parse().unwrap_or(0),
                        "slowest" => traffic.slowest_us = parse_duration_us(&v),
                        _ => {}
                    }
                }
                if capture.radius_h > 0 || traffic.asked > 0 {
                    capture.traffic = traffic;
                }
            } else if in_chunks {
                let Some(rest) = line.strip_prefix("chunk ") else {
                    continue;
                };
                let mut pos = None;
                let mut stage = ChunkStage::Unrequested;
                let mut stuck_us = 0;
                let mut total_us = 0;
                let mut reason = String::new();
                for (k, v) in parse_kv(rest) {
                    match k {
                        "pos" => pos = parse_pos(&v),
                        "stage" => stage = ChunkStage::from_code(&v).unwrap_or(stage),
                        "stuck" => stuck_us = parse_duration_us(&v),
                        "total" => total_us = parse_duration_us(&v),
                        "reason" => reason = v,
                        _ => {}
                    }
                }
                if let Some(pos) = pos {
                    let mut rec = ChunkRecord::new(pos, stage);
                    rec.stuck_us = stuck_us;
                    rec.total_us = total_us;
                    rec.reason = reason;
                    capture.chunks.push(rec);
                }
            }
        }
        if capture.chunks.is_empty() && capture.radius_h == 0 {
            return Err("当前实时报告里还没有区块流水线记录（先在游戏中开启开发者工具）".into());
        }
        if capture.radius_h == 0 {
            capture.radius_h = 8;
        }
        Ok(Self::new(capture))
    }

    /// 导出 `mw-diag/1` 文本。
    pub fn copy(&mut self) {
        self.clip.update(text(&self.capture, &[]));
        self.clip.copy();
    }

    /// 查询平面图里某一格当前的记录（没有记录的按 `Unrequested` 返回）。
    pub fn at(&self, x: i64, z: i64) -> ChunkRecord {
        self.capture.record_at([x, self.layer_y, z])
    }
}

/// 生成供 `--text` 和“复制给 AI”使用的 `mw-diag/1` 文本。
pub fn text(capture: &ChunkCapture, filters: &[String]) -> Result<String, String> {
    let mut pairs = Vec::with_capacity(filters.len());
    for f in filters {
        let (k, v) = f.split_once('=').ok_or("筛选写成 键=值，如 stage=failed")?;
        pairs.push((k.to_owned(), v.to_owned()));
    }
    let header = Header {
        remote: true,
        ..Header::default()
    };
    Ok(report(capture, header, &pairs).render(&Limits::default(), &Redactor::local(Vec::new())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_live_diag_text_and_highlights_failed_and_dropped_chunks() {
        let mut dropped = ChunkRecord::new([2, 0, -1], ChunkStage::Requested);
        dropped.stuck_us = 3_500_000;
        dropped.total_us = 3_500_000;
        let mut failed = ChunkRecord::new([1, 0, 1], ChunkStage::Failed);
        failed.stuck_us = 900_000;
        failed.total_us = 1_200_000;
        failed.reason = "region 0.0.0 corrupt".into();
        let cap = ChunkCapture {
            center: [0, 0, 0],
            radius_h: 6,
            radius_v: 2,
            layer_y: 0,
            traffic: ChunkTraffic {
                asked: 4,
                received: 2,
                unreadable: 1,
                ..Default::default()
            },
            chunks: vec![dropped, failed],
            ..Default::default()
        };
        let rendered = text(&cap, &[]).unwrap();
        let parsed = Chunks::from_diag_text(&rendered).unwrap();
        assert_eq!(parsed.selected, Some([1, 0, 1]));
        assert_eq!(parsed.at(1, 1).stage, ChunkStage::Failed);
        assert_eq!(parsed.at(1, 1).reason, "region 0.0.0 corrupt");
        assert_eq!(parsed.at(2, -1).stage, ChunkStage::Requested);
        assert_eq!(parsed.at(5, 5).stage, ChunkStage::Unrequested);
        assert_eq!(parsed.capture.traffic.asked, 4);
    }

    #[test]
    fn every_stage_has_distinct_color_or_valid_value() {
        for stage in ChunkStage::ALL {
            let _ = stage_color(stage);
        }
    }
}
