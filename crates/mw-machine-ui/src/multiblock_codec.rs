//! 多方块平行扩容配置、无容器直连化工路由与副产闭环状态的紧凑二进制编解码与校验。
//!
//! 字节布局（小端序）：
//! - `4B` 魔数 `"MWMB"`
//! - `1B` 协议版本（当前为 `1`）
//! - `ParallelConfig` 定长字段
//! - `u16` 路由条数 + 变长 `DirectRoute` 列表
//! - `u16` 副产快照条数 + 变长 `ByproductLoopSnapshot` 列表
//! - `4B` FNV-1a 32 位校验和（覆盖除尾部 4 字节外的全部载荷）

use crate::byproduct_atlas::{ByproductPath, LoopStatus, ResourceKind, ResourceRef};
use crate::multiblock_expand::ExpansionSpec;

pub use crate::multiblock_codec_io::{decode_plan, encode_plan, fnv1a_32};

/// 二进制载荷魔数。
pub const CODEC_MAGIC: [u8; 4] = *b"MWMB";
/// 当前支持的协议版本号。
pub const CODEC_VERSION: u8 = 1;
/// 单条资源键的最大 UTF-8 字节长度。
pub const MAX_KEY_BYTES: usize = 64;
/// 单份载荷允许的最大路由条数。
pub const MAX_ROUTES: usize = 256;
/// 单份载荷允许的最大副产快照条数。
pub const MAX_BYPRODUCTS: usize = 256;
/// 单条副产快照允许记录的最大可达配方数量。
pub const MAX_RECIPES_PER_SNAPSHOT: usize = 128;

/// 编解码与语义校验错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodecError {
    /// 魔数不匹配。
    BadMagic,
    /// 不支持的协议版本。
    UnsupportedVersion(u8),
    /// 输入字节提前结束。
    Truncated,
    /// 尾部存在多余字节。
    TrailingBytes(usize),
    /// 非法枚举编码值。
    InvalidEnum(&'static str, u8),
    /// 字段未通过语义校验。
    InvalidField(&'static str),
    /// 字符串长度超出上限。
    StringTooLong(&'static str, usize),
    /// 集合元素数量超出上限。
    CountTooLarge(&'static str, usize),
    /// 字符串不是合法 UTF-8。
    InvalidUtf8(&'static str),
    /// 校验和不匹配。
    ChecksumMismatch {
        /// 载荷尾部记录的期望校验和。
        expected: u32,
        /// 按载荷主体重新计算的实际校验和。
        actual: u32,
    },
}

/// 多方块平行扩容的紧凑配置载荷。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParallelConfig {
    /// 基础单机并发批次（至少 1）。
    pub base_parallel: u32,
    /// 当前输入仓数量。
    pub input_hatches: u32,
    /// 当前能量仓数量。
    pub energy_hatches: u32,
    /// 每并发所需的输入仓数量（至少 1）。
    pub hatches_per_parallel: u32,
    /// 每并发功耗。
    pub power_per_parallel: u64,
    /// 单个能量仓额定供电容量。
    pub energy_hatch_capacity: u64,
    /// 每新增 1 个并列单元可复用的共享结构壁砌块数。
    pub shared_wall_cells: u32,
    /// 单个独立单元的结构壁砌块总数。
    pub unit_shell_cells: u32,
    /// 期望目标并发数（至少 1）。
    pub target_parallel: u32,
    /// 是否支持管道直连流体、无需手工容器。
    pub pipe_direct: bool,
}

impl ParallelConfig {
    /// 校验扩容配置字段合法性。
    pub fn validate(&self) -> Result<(), CodecError> {
        if self.base_parallel == 0 {
            return Err(CodecError::InvalidField("base_parallel"));
        }
        if self.hatches_per_parallel == 0 {
            return Err(CodecError::InvalidField("hatches_per_parallel"));
        }
        if self.target_parallel == 0 {
            return Err(CodecError::InvalidField("target_parallel"));
        }
        if self.shared_wall_cells > self.unit_shell_cells {
            return Err(CodecError::InvalidField("shared_wall_cells"));
        }
        if self.power_per_parallel > 0 && self.energy_hatch_capacity == 0 {
            return Err(CodecError::InvalidField("energy_hatch_capacity"));
        }
        Ok(())
    }

    /// 转换为 [`ExpansionSpec`] 供扩容建议计算器复用。
    pub fn to_expansion_spec(self, name: impl Into<String>) -> ExpansionSpec {
        ExpansionSpec {
            name: name.into(),
            base_parallel: self.base_parallel,
            current_input_hatches: self.input_hatches,
            current_energy_hatches: self.energy_hatches,
            hatches_per_parallel: self.hatches_per_parallel,
            power_per_parallel: self.power_per_parallel,
            energy_hatch_capacity: self.energy_hatch_capacity,
            shared_wall_cells: self.shared_wall_cells,
            unit_shell_cells: self.unit_shell_cells,
            target_parallel: self.target_parallel,
            supports_pipe_direct: self.pipe_direct,
        }
    }
}

/// 一条无容器直连化工路由描述。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectRoute {
    /// 路由编号。
    pub route_id: u32,
    /// 上游资源键。
    pub source_key: String,
    /// 下游资源键。
    pub target_key: String,
    /// 资源类别（物品或流体）。
    pub kind: ResourceKind,
    /// 是否支持管道直连、无需容器搬运。
    pub fluid_direct: bool,
    /// 管道额定最大流量（毫升/秒，物品路由可为 0）。
    pub max_rate_ml_per_s: u64,
}

impl DirectRoute {
    /// 校验路由描述是否合法。
    pub fn validate(&self) -> Result<(), CodecError> {
        check_key("source_key", &self.source_key)?;
        check_key("target_key", &self.target_key)?;
        if self.kind == ResourceKind::Fluid && self.fluid_direct && self.max_rate_ml_per_s == 0 {
            return Err(CodecError::InvalidField("max_rate_ml_per_s"));
        }
        Ok(())
    }
}

/// 一条副产物闭环查询结果的紧凑快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ByproductLoopSnapshot {
    /// 起点副产物资源引用。
    pub origin: ResourceRef,
    /// 闭环状态分类。
    pub status: LoopStatus,
    /// 是否会堵住产线。
    pub blocks_line: bool,
    /// 下游所有配方是否都支持无容器直连。
    pub pipe_direct_all: bool,
    /// 参与闭环的节点数量。
    pub cycle_node_count: u16,
    /// 可达下游配方编号列表。
    pub reachable_recipes: Vec<u32>,
}

impl ByproductLoopSnapshot {
    /// 从 [`ByproductPath`] 构建可序列化的紧凑快照。
    pub fn from_path(path: &ByproductPath) -> Self {
        let cycle_node_count = path.cycle_nodes.len().min(u16::MAX as usize) as u16;
        Self {
            origin: path.origin.clone(),
            status: path.status,
            blocks_line: path.blocks_line,
            pipe_direct_all: path.pipe_direct_all,
            cycle_node_count,
            reachable_recipes: path.reachable_recipes.clone(),
        }
    }

    /// 校验副产闭环快照语义一致性。
    pub fn validate(&self) -> Result<(), CodecError> {
        check_key("origin.key", &self.origin.key)?;
        if self.reachable_recipes.len() > MAX_RECIPES_PER_SNAPSHOT {
            return Err(CodecError::CountTooLarge(
                "reachable_recipes",
                self.reachable_recipes.len(),
            ));
        }
        match self.status {
            LoopStatus::ClosedLoop if self.cycle_node_count == 0 => {
                return Err(CodecError::InvalidField("cycle_node_count"));
            }
            LoopStatus::DeadEnd if !self.blocks_line => {
                return Err(CodecError::InvalidField("blocks_line"));
            }
            LoopStatus::Refined | LoopStatus::DeadEnd if self.cycle_node_count > 0 => {
                return Err(CodecError::InvalidField("cycle_node_count"));
            }
            _ => {}
        }
        Ok(())
    }
}

/// 完整的多方块扩容、直连路由与副产闭环状态载荷。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiblockPlanPayload {
    /// 平行扩容配置。
    pub parallel: ParallelConfig,
    /// 直连化工路由表。
    pub routes: Vec<DirectRoute>,
    /// 副产物闭环快照列表。
    pub byproducts: Vec<ByproductLoopSnapshot>,
}

/// 校验整份载荷。
pub fn validate_plan(payload: &MultiblockPlanPayload) -> Result<(), CodecError> {
    payload.parallel.validate()?;
    if payload.routes.len() > MAX_ROUTES {
        return Err(CodecError::CountTooLarge("routes", payload.routes.len()));
    }
    if payload.byproducts.len() > MAX_BYPRODUCTS {
        return Err(CodecError::CountTooLarge(
            "byproducts",
            payload.byproducts.len(),
        ));
    }
    for route in &payload.routes {
        route.validate()?;
    }
    for bp in &payload.byproducts {
        bp.validate()?;
    }
    Ok(())
}

fn check_key(field: &'static str, key: &str) -> Result<(), CodecError> {
    if key.is_empty() {
        return Err(CodecError::InvalidField(field));
    }
    if key.len() > MAX_KEY_BYTES {
        return Err(CodecError::StringTooLong(field, key.len()));
    }
    Ok(())
}
