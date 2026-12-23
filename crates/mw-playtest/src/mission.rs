//! 试玩任务剧本、时钟模式、令牌预算与玩家画像契约。

use crate::profile::AgentProfile;
use serde::{Deserialize, Serialize};

/// 试玩期间的游戏时钟推进模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ClockMode {
    /// 真实时间推进；联机与性能敏感任务必须使用此模式。
    #[default]
    Realtime,
    /// 单机思考暂停：代理推理等待期间暂停模拟，避免超时误判。
    ThinkPause,
}

/// 代理试玩的资源与步骤预算。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenBudget {
    /// 最大输入令牌数。
    pub max_input_tokens: u64,
    /// 最大输出令牌数。
    pub max_output_tokens: u64,
    /// 最大动作步数。
    pub max_steps: u64,
    /// 最大允许运行时长（秒，由外部运行器计量）。
    pub max_elapsed_secs: u64,
}

impl Default for TokenBudget {
    fn default() -> Self {
        Self {
            max_input_tokens: 200_000,
            max_output_tokens: 32_000,
            max_steps: 200,
            max_elapsed_secs: 600,
        }
    }
}

impl TokenBudget {
    /// 判断任一项预算是否已耗尽。
    pub const fn is_exhausted(
        &self,
        input_used: u64,
        output_used: u64,
        steps_used: u64,
        elapsed_secs: u64,
    ) -> bool {
        input_used >= self.max_input_tokens
            || output_used >= self.max_output_tokens
            || steps_used >= self.max_steps
            || elapsed_secs >= self.max_elapsed_secs
    }
}

/// 单次试玩任务剧本定义。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissionSpec {
    /// 稳定任务标识。
    pub id: String,
    /// 任务标题。
    pub title: String,
    /// 玩家视角目标描述。
    pub goal: String,
    /// 目标代理运行模式。
    #[serde(default)]
    pub profile: AgentProfile,
    /// 期望时钟模式。
    #[serde(default)]
    pub clock_mode: ClockMode,
    /// 是否为联机任务（为真时强制 [`ClockMode::Realtime`]）。
    #[serde(default)]
    pub multiplayer: bool,
    /// 是否为性能敏感任务（为真时强制 [`ClockMode::Realtime`]）。
    #[serde(default)]
    pub perf_sensitive: bool,
    /// 可选固定世界种子。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
    /// 资源与步骤预算。
    #[serde(default)]
    pub budget: TokenBudget,
    /// 关键里程碑检查点描述。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checkpoints: Vec<String>,
    /// 成功验收条件列表。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub success_criteria: Vec<String>,
}

impl MissionSpec {
    /// 返回实际生效的时钟模式：联机或性能敏感任务强制为 [`ClockMode::Realtime`]。
    pub const fn effective_clock_mode(&self) -> ClockMode {
        if self.multiplayer || self.perf_sensitive {
            ClockMode::Realtime
        } else {
            self.clock_mode
        }
    }
}

/// 玩家画像定义，指导试玩代理的行为风格与体验关注点。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersonaSpec {
    /// 稳定画像标识。
    pub id: String,
    /// 画像显示名称。
    pub name: String,
    /// 经验水平标签（如 `novice`、`regular`、`veteran`）。
    pub experience_level: String,
    /// 行为风格概述。
    pub play_style: String,
    /// 是否偏重依据空间音效线索做决策。
    #[serde(default)]
    pub prefers_audio_cues: bool,
    /// 是否偏重纯键盘/无障碍操作。
    #[serde(default)]
    pub prefers_keyboard_only: bool,
    /// 重点关注的体验维度列表。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub focus_areas: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effective_clock_mode_forces_realtime_for_multiplayer_and_perf() {
        let base = MissionSpec {
            id: "m1".to_string(),
            title: "基础循环".to_string(),
            goal: "完成建档与保存".to_string(),
            profile: AgentProfile::Authentic,
            clock_mode: ClockMode::ThinkPause,
            multiplayer: false,
            perf_sensitive: false,
            seed: Some(42),
            budget: TokenBudget::default(),
            checkpoints: vec!["title".to_string()],
            success_criteria: vec!["saved".to_string()],
        };
        assert_eq!(base.effective_clock_mode(), ClockMode::ThinkPause);

        let mut mp = base.clone();
        mp.multiplayer = true;
        assert_eq!(mp.effective_clock_mode(), ClockMode::Realtime);

        let mut perf = base;
        perf.perf_sensitive = true;
        assert_eq!(perf.effective_clock_mode(), ClockMode::Realtime);
    }

    #[test]
    fn token_budget_exhaustion() {
        let b = TokenBudget {
            max_input_tokens: 100,
            max_output_tokens: 50,
            max_steps: 10,
            max_elapsed_secs: 60,
        };
        assert!(!b.is_exhausted(99, 49, 9, 59));
        assert!(b.is_exhausted(100, 0, 0, 0));
        assert!(b.is_exhausted(0, 50, 0, 0));
        assert!(b.is_exhausted(0, 0, 10, 0));
        assert!(b.is_exhausted(0, 0, 0, 60));
    }
}
