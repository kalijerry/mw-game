//! 创作方块套件纯底座规则状态机。
//!
//! 覆盖指令方块、结构方块、拼图方块、屏障、可调光源与调试棒的纯内存状态机与变换规则。
//! 不依赖世界存储、网络、渲染器、墙钟、线程或真实文件系统 I/O；世界坐标统一使用 64 位
//! [`mw_coord::Coord`]。

pub mod codec;
mod codec_wire;
mod structure;
mod tools;

pub use codec::{
    crc32_ieee, decode_snapshot, encode_snapshot, CreatorBlockSnapshot, SnapshotCodecError,
    MAX_CODEC_STRING_LEN, MAX_SNAPSHOT_BYTES, SNAPSHOT_MAGIC, SNAPSHOT_VERSION,
};
pub use structure::{
    transform_local_coord, transform_offset, StructureBlockConfig, StructureError, StructureMirror,
    StructureMode, StructureRotation, MAX_INTEGRITY_BP,
};
pub use tools::{
    barrier_is_solid, barrier_is_visible, BlockFacing, CreatorBlockError, DebugStickState,
    JigsawConfig, LightBlockState, MAX_LIGHT_LEVEL,
};

/// 创作方块全局策略开关。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CreatorBlockPolicy {
    /// 是否允许执行指令方块（关闭时任何模式与信号都不会触发）。
    pub command_blocks_enabled: bool,
}

impl Default for CreatorBlockPolicy {
    fn default() -> Self {
        Self {
            command_blocks_enabled: true,
        }
    }
}

/// 指令方块类型。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CommandBlockKind {
    /// 脉冲型：每次信号上升沿触发一次。
    #[default]
    Impulse,
    /// 循环型：激活期间每刻尝试触发一次。
    Repeat,
    /// 连锁型：由前序指令块驱动触发。
    Chain,
}

/// 指令方块激活评估结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandTriggerResult {
    /// 本次应当执行命令。
    Execute,
    /// 全局禁用开关已关闭。
    Disabled,
    /// 未满足触发信号或上升沿条件。
    NotTriggered,
    /// 条件型指令方块因前序未成功而跳过。
    SkippedCondition,
}

/// 指令方块配置与边沿触发状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommandBlockState {
    /// 指令方块类型（脉冲 / 循环 / 连锁）。
    pub kind: CommandBlockKind,
    /// 是否为条件型（要求前序命令执行成功）。
    pub conditional: bool,
    /// 是否保持开启（忽略外部电路信号）。
    pub always_active: bool,
    /// 待执行命令文本（支持多行）。
    pub command: String,
    /// 上一次采样时的有效信号状态，用于上升沿检测。
    pub last_signal: bool,
    /// 最近一次命令执行是否成功。
    pub last_success: bool,
    /// 累计成功触发次数。
    pub success_count: u32,
}

impl CommandBlockState {
    /// 构造一个指定三型与模式的指令方块状态。
    #[must_use]
    pub fn new(
        kind: CommandBlockKind,
        conditional: bool,
        always_active: bool,
        command: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            conditional,
            always_active,
            command: command.into(),
            last_signal: false,
            last_success: false,
            success_count: 0,
        }
    }

    /// 评估本次信号或游戏刻是否触发指令执行，并推进上升沿状态。
    pub fn evaluate_trigger(
        &mut self,
        policy: CreatorBlockPolicy,
        powered: bool,
        prev_succeeded: bool,
    ) -> CommandTriggerResult {
        let active = self.always_active || powered;
        let rising_edge = active && !self.last_signal;
        self.last_signal = active;

        if !policy.command_blocks_enabled {
            return CommandTriggerResult::Disabled;
        }
        let signal_ok = match self.kind {
            CommandBlockKind::Impulse => rising_edge,
            CommandBlockKind::Repeat | CommandBlockKind::Chain => active,
        };
        if !signal_ok {
            return CommandTriggerResult::NotTriggered;
        }
        if self.conditional && !prev_succeeded {
            return CommandTriggerResult::SkippedCondition;
        }
        CommandTriggerResult::Execute
    }

    /// 记录一次执行结果，供后续条件型连锁块读取。
    pub fn record_outcome(&mut self, succeeded: bool) {
        self.last_success = succeeded;
        if succeeded {
            self.success_count = self.success_count.saturating_add(1);
        }
    }

    /// 拆解多行命令文本（去除首尾空白与空行）。
    #[must_use]
    pub fn command_lines(&self) -> Vec<&str> {
        self.command
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect()
    }
}
