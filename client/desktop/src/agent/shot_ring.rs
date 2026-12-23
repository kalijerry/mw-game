//! 代理截图突发环：以条数与总字节双上限保存最近截图，并支持异常时自动落盘。
#![allow(dead_code)] // 查询与落盘入口留待 #3647 组合接线

use std::collections::VecDeque;
use std::fs;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

/// 默认突发环最多保留的截图张数。
pub const DEFAULT_RING_CAP: usize = 32;
/// 默认突发环最多占用的总字节数（16 MiB）。
pub const DEFAULT_MAX_RING_BYTES: usize = 16 * 1024 * 1024;

/// 突发环中的单张截图记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RingShot {
    /// 渲染帧序号。
    pub frame_index: u64,
    /// 游戏模拟拍号。
    pub sim_tick: u64,
    /// 相对会话开始的毫秒数。
    pub elapsed_ms: u64,
    /// 安全文件名（不含目录前缀）。
    pub file_name: String,
    /// 图片宽度（像素）。
    pub width: u32,
    /// 图片高度（像素）。
    pub height: u32,
    /// 图片原始字节（如 PNG）。
    pub bytes: Vec<u8>,
}

/// 具备条数与总字节双重容量封顶的截图环形缓冲。
pub struct ShotRing {
    cap: usize,
    max_bytes: usize,
    total_bytes: usize,
    next_id: u64,
    dropped: u64,
    items: VecDeque<RingShot>,
}

impl Default for ShotRing {
    fn default() -> Self {
        Self::new(DEFAULT_RING_CAP, DEFAULT_MAX_RING_BYTES)
    }
}

impl ShotRing {
    /// 创建指定条数上限与总字节上限的截图突发环。
    pub fn new(cap: usize, max_bytes: usize) -> Self {
        Self {
            cap: cap.max(1),
            max_bytes: max_bytes.max(1),
            total_bytes: 0,
            next_id: 1,
            dropped: 0,
            items: VecDeque::new(),
        }
    }

    /// 推入一张截图字节缓冲；若单张超过总字节上限则直接丢弃并返回 `false`。
    pub fn push(
        &mut self,
        frame_index: u64,
        sim_tick: u64,
        elapsed_ms: u64,
        width: u32,
        height: u32,
        bytes: Vec<u8>,
    ) -> bool {
        let len = bytes.len();
        if len > self.max_bytes {
            self.dropped += 1;
            return false;
        }
        while self.items.len() >= self.cap || self.total_bytes.saturating_add(len) > self.max_bytes
        {
            let Some(evicted) = self.items.pop_front() else {
                break;
            };
            self.total_bytes = self.total_bytes.saturating_sub(evicted.bytes.len());
            self.dropped += 1;
        }
        let file_name = format!("frame-{:06}.png", self.next_id);
        self.next_id += 1;
        self.total_bytes += len;
        self.items.push_back(RingShot {
            frame_index,
            sim_tick,
            elapsed_ms,
            file_name,
            width,
            height,
            bytes,
        });
        true
    }

    /// 从磁盘读取已完成截图并写入突发环；文件超过容量上限时跳过。
    pub fn push_file(
        &mut self,
        path: &Path,
        frame_index: u64,
        sim_tick: u64,
        elapsed_ms: u64,
        width: u32,
        height: u32,
    ) -> std::io::Result<bool> {
        if fs::metadata(path)?.len() > self.max_bytes as u64 {
            self.dropped += 1;
            return Ok(false);
        }
        let bytes = fs::read(path)?;
        Ok(self.push(frame_index, sim_tick, elapsed_ms, width, height, bytes))
    }

    /// 当前环内截图数量。
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// 环是否为空。
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// 当前环内截图占用的总字节数。
    pub fn total_bytes(&self) -> usize {
        self.total_bytes
    }

    /// 因容量封顶而淘汰或丢弃的累计张数。
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    /// 返回按时间先后排列的所有截图引用。
    pub fn entries(&self) -> Vec<&RingShot> {
        self.items.iter().collect()
    }

    /// 返回最新 `limit` 张截图（仍保持从旧到新顺序）。
    pub fn recent(&self, limit: usize) -> Vec<&RingShot> {
        let skip = self.items.len().saturating_sub(limit);
        self.items.iter().skip(skip).collect()
    }

    /// 按数量与总字节预算将最新截图落盘到 `dir`，返回写出的安全文件名列表。
    pub fn dump_to_dir(
        &self,
        dir: &Path,
        max_files: usize,
        max_total_bytes: usize,
    ) -> std::io::Result<Vec<String>> {
        if max_files == 0 || max_total_bytes == 0 || self.items.is_empty() {
            return Ok(Vec::new());
        }
        let mut selected = Vec::new();
        let mut budget = max_total_bytes;
        for shot in self.items.iter().rev() {
            if selected.len() >= max_files {
                break;
            }
            if shot.bytes.len() > budget {
                continue;
            }
            budget -= shot.bytes.len();
            selected.push(shot);
        }
        selected.reverse();
        if selected.is_empty() {
            return Ok(Vec::new());
        }
        fs::create_dir_all(dir)?;
        let mut written = Vec::with_capacity(selected.len());
        for shot in selected {
            let safe = sanitize_file_name(&shot.file_name);
            fs::write(dir.join(&safe), &shot.bytes)?;
            written.push(safe);
        }
        Ok(written)
    }
}

fn sanitize_file_name(name: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("shot.png");
    let cleaned: String = base
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .collect();
    if cleaned.is_empty() || cleaned.starts_with('.') {
        "shot.png".to_string()
    } else {
        cleaned
    }
}

static GLOBAL_RING: OnceLock<Mutex<ShotRing>> = OnceLock::new();

fn global_ring() -> &'static Mutex<ShotRing> {
    GLOBAL_RING.get_or_init(|| Mutex::new(ShotRing::default()))
}

/// 供 `shot.rs` 在截图写盘完成后调用，将图片收入全局突发环。
pub(crate) fn record_shot_from_agent(path: &Path, width: u32, height: u32) {
    let (sim_tick, frame_index, elapsed_ms) = super::oracle::current_clock();
    if let Ok(mut ring) = global_ring().lock() {
        let _ = ring.push_file(path, frame_index, sim_tick, elapsed_ms, width, height);
    }
}

/// 只读借用全局突发环执行回调（如导出证据包截图）。
pub fn with_global<R>(f: impl FnOnce(&ShotRing) -> R) -> Option<R> {
    global_ring().lock().ok().map(|r| f(&r))
}

/// 查询全局突发环状态：`(当前张数, 总字节数, 累计丢弃张数)`。
pub fn global_stats() -> (usize, usize, u64) {
    with_global(|r| (r.len(), r.total_bytes(), r.dropped())).unwrap_or((0, 0, 0))
}

/// 返回全局突发环中所有截图的脱敏元数据（不含原始字节与绝对路径）。
pub fn global_metadata(limit: usize) -> Vec<serde_json::Value> {
    with_global(|r| {
        r.recent(limit)
            .into_iter()
            .map(|s| {
                serde_json::json!({
                    "file_name": s.file_name, "frame_index": s.frame_index,
                    "sim_tick": s.sim_tick, "elapsed_ms": s.elapsed_ms,
                    "width": s.width, "height": s.height, "bytes": s.bytes.len(),
                })
            })
            .collect()
    })
    .unwrap_or_default()
}

/// 将全局突发环中的最新截图导出到指定目录（用于异常自动落盘）。
pub fn dump_global_to_dir(
    dir: &Path,
    max_files: usize,
    max_total_bytes: usize,
) -> std::io::Result<Vec<String>> {
    let ring = global_ring()
        .lock()
        .map_err(|_| std::io::Error::other("shot ring lock poisoned"))?;
    ring.dump_to_dir(dir, max_files, max_total_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_enforces_count_and_byte_caps_and_dumps_newest() {
        let mut ring = ShotRing::new(3, 10);
        assert!(ring.push(1, 10, 100, 2, 2, vec![1; 4]));
        assert!(ring.push(2, 20, 200, 2, 2, vec![2; 4]));
        assert!(ring.push(3, 30, 300, 2, 2, vec![3; 4]));
        assert_eq!((ring.len(), ring.total_bytes(), ring.dropped()), (2, 8, 1));
        assert_eq!(ring.entries()[0].frame_index, 2);
        assert!(!ring.push(4, 40, 400, 4, 4, vec![9; 11]));
        assert_eq!((ring.len(), ring.dropped()), (2, 2));

        let mut count_ring = ShotRing::new(2, 100);
        for i in 1..=5 {
            assert!(count_ring.push(i, i * 10, i * 16, 1, 1, vec![i as u8; 2]));
        }
        assert_eq!((count_ring.len(), count_ring.dropped()), (2, 3));
        let frames: Vec<u64> = count_ring.entries().iter().map(|s| s.frame_index).collect();
        assert_eq!(frames, vec![4, 5]);

        let dir = std::env::temp_dir().join(format!("mw-shot-ring-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let written = count_ring.dump_to_dir(&dir, 1, 10).unwrap();
        assert_eq!(written.len(), 1);
        assert_eq!(fs::read(dir.join(&written[0])).unwrap(), vec![5, 5]);
        let _ = fs::remove_dir_all(&dir);
    }
}
