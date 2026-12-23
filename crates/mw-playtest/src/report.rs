//! 试玩反馈报告、问题分级与确定性去重指纹契约。

use crate::mission::ClockMode;
use crate::profile::AgentProfile;
use mw_coord::Coord;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// 反馈问题类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingCategory {
    /// 功能缺陷或逻辑错误。
    Bug,
    /// 交互体验或引导问题。
    Ux,
    /// 画面渲染异常。
    Visual,
    /// 音频线索或输出异常。
    Audio,
    /// 帧率或卡顿性能问题。
    Performance,
    /// 语义树或无障碍操作问题。
    Accessibility,
    /// 进度阻塞或目标不可达。
    Progression,
    /// 软锁或无法退出当前状态。
    SoftLock,
}

impl FindingCategory {
    /// 返回稳定的小写分类名。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bug => "bug",
            Self::Ux => "ux",
            Self::Visual => "visual",
            Self::Audio => "audio",
            Self::Performance => "performance",
            Self::Accessibility => "accessibility",
            Self::Progression => "progression",
            Self::SoftLock => "soft_lock",
        }
    }
}

/// 反馈问题严重程度（按严重度从高到低排列）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// 阻断核心流程或崩溃。
    Blocker,
    /// 明显影响体验或主流程。
    Major,
    /// 可绕过的局部缺陷。
    Minor,
    /// 细节建议或润色。
    Nit,
}

/// 单条结构化试玩发现。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    /// 确定性去重指纹（可由 [`dedup_fingerprint`] 生成）。
    pub fingerprint: String,
    /// 问题类别。
    pub category: FindingCategory,
    /// 严重程度。
    pub severity: Severity,
    /// 问题标题。
    pub title: String,
    /// 问题说明。
    pub summary: String,
    /// 复现步骤摘要。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repro_steps: Vec<String>,
    /// 关联证据文件或事件序号引用。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence_refs: Vec<String>,
    /// 可选关联世界坐标（固定 64 位 [`Coord`]）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<[Coord; 3]>,
}

/// 单次试玩会话产出的反馈报告。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedbackReport {
    /// 报告模式版本。
    pub schema_version: u32,
    /// 任务标识。
    pub mission_id: String,
    /// 玩家画像标识。
    pub persona_id: String,
    /// 运行模式。
    pub profile: AgentProfile,
    /// 实际生效的时钟模式。
    pub clock_mode: ClockMode,
    /// 是否达成任务验收目标。
    pub completed: bool,
    /// 体验总结。
    pub summary: String,
    /// 去重后的问题发现列表。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<Finding>,
    /// 总执行步数。
    #[serde(default)]
    pub steps_taken: u64,
    /// 经过的游戏模拟拍数。
    #[serde(default)]
    pub sim_ticks_elapsed: u64,
    /// 可选证据清单相对路径。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence_manifest: Option<String>,
}

impl FeedbackReport {
    /// 按 [`Finding::fingerprint`] 原地去重，保留首次出现的记录并保持原有顺序。
    pub fn deduplicate_findings(&mut self) {
        let mut seen = BTreeSet::new();
        self.findings.retain(|f| seen.insert(f.fingerprint.clone()));
    }
}

/// 计算跨进程、跨平台确定的 64 位去重指纹。
///
/// 对标题与关键组件名执行空白折叠与 ASCII 小写规范化，使用固定参数的 64 位
/// FNV-1a 散列输出 `pt-<16 位小写十六进制>`，避免受随机哈希种子影响。
pub fn dedup_fingerprint(category: FindingCategory, title: &str, key_component: &str) -> String {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;

    let mut hash = OFFSET_BASIS;
    let feed = |h: &mut u64, byte: u8| {
        *h ^= u64::from(byte);
        *h = h.wrapping_mul(PRIME);
    };
    let feed_norm = |h: &mut u64, text: &str| {
        let mut prev_space = false;
        for ch in text.trim().chars() {
            if ch.is_whitespace() {
                if !prev_space {
                    feed(h, b' ');
                    prev_space = true;
                }
            } else {
                prev_space = false;
                let mut buf = [0u8; 4];
                let norm = ch.to_ascii_lowercase();
                for &b in norm.encode_utf8(&mut buf).as_bytes() {
                    feed(h, b);
                }
            }
        }
    };

    for &b in category.as_str().as_bytes() {
        feed(&mut hash, b);
    }
    feed(&mut hash, 0);
    feed_norm(&mut hash, title);
    feed(&mut hash, 0);
    feed_norm(&mut hash, key_component);
    format!("pt-{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedup_fingerprint_is_deterministic_and_normalizes_whitespace_case() {
        let a = dedup_fingerprint(FindingCategory::Ux, "Button  Unreachable", "Inventory.Save");
        let b = dedup_fingerprint(
            FindingCategory::Ux,
            "  button unreachable  ",
            "inventory.save",
        );
        let c = dedup_fingerprint(FindingCategory::Bug, "button unreachable", "inventory.save");
        let d = dedup_fingerprint(FindingCategory::Ux, "button unreachable", "inventory.load");
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_ne!(a, d);
        assert_eq!(a.len(), 19);
        assert!(a.starts_with("pt-"));
    }

    #[test]
    fn deduplicate_findings_preserves_first_occurrence() {
        let fp = dedup_fingerprint(FindingCategory::Audio, "step sound clipped", "sfx.step");
        let mut report = FeedbackReport {
            schema_version: 1,
            mission_id: "m1".to_string(),
            persona_id: "novice".to_string(),
            profile: AgentProfile::Authentic,
            clock_mode: ClockMode::ThinkPause,
            completed: true,
            summary: "ok".to_string(),
            findings: vec![
                Finding {
                    fingerprint: fp.clone(),
                    category: FindingCategory::Audio,
                    severity: Severity::Minor,
                    title: "first".to_string(),
                    summary: "a".to_string(),
                    repro_steps: vec![],
                    evidence_refs: vec![],
                    location: None,
                },
                Finding {
                    fingerprint: fp,
                    category: FindingCategory::Audio,
                    severity: Severity::Major,
                    title: "second".to_string(),
                    summary: "b".to_string(),
                    repro_steps: vec![],
                    evidence_refs: vec![],
                    location: None,
                },
            ],
            steps_taken: 10,
            sim_ticks_elapsed: 200,
            evidence_manifest: None,
        };
        report.deduplicate_findings();
        assert_eq!(report.findings.len(), 1);
        assert_eq!(report.findings[0].title, "first");
    }
}
