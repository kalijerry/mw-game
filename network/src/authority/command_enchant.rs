//! 铭刻附魔权威命令 `EnchantCmd` 类型定义与 `mw-actions` 转换。
//!
//! 客户端不提交 `world_seed`；服务端统一使用自身权威 `world_seed` 与环境共鸣阵扫描结果。

#[cfg_attr(not(test), allow(dead_code))]
pub(super) mod anvil;
pub(super) mod armor;
mod armor_hit;

use mw_actions::enchant::EnchantOp;
use mw_coord::Coord;

/// `AuthorityCommand::Enchant` 的命令标签字节。
pub(super) const TAG: u8 = 29;

/// 铭刻附魔操作载荷（服务端权威执行）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EnchantCmd {
    /// 铭刻台铭刻（装备或 `blank_scroll` -> `inscribed_scroll`）。
    Inscribe {
        /// 铭刻台方块坐标。
        table_pos: [Coord; 3],
        /// 主背包槽位。
        slot: u16,
        /// 候选路线下标（0 稳健、1 专精、2 禁忌冒险）。
        route_index: u8,
    },
    /// 铭刻台手动重调候选池（`10 xp + quartz × 1`）。
    Retune {
        /// 铭刻台方块坐标。
        table_pos: [Coord; 3],
    },
    /// 重铸融合台转移/合并词条。
    Transfer {
        /// 融合台方块坐标。
        forge_pos: [Coord; 3],
        /// 目标装备槽位。
        dst_slot: u16,
        /// 源卷轴或源装备槽位。
        src_slot: u16,
        /// 词条稳定 ID。
        entry_id: String,
    },
    /// 重铸融合台同级升阶（`L + L -> L + 1`）。
    Upgrade {
        /// 融合台方块坐标。
        forge_pos: [Coord; 3],
        /// 目标装备槽位。
        dst_slot: u16,
        /// 源卷轴或源装备槽位。
        src_slot: u16,
        /// 词条稳定 ID。
        entry_id: String,
    },
    /// 重铸融合台印模拓印（`imprints_used < 2`）。
    Imprint {
        /// 融合台方块坐标。
        forge_pos: [Coord; 3],
        /// 源装备槽位。
        src_slot: u16,
        /// 词条稳定 ID。
        entry_id: String,
    },
    /// 祛魔解刻台净洗常规词条或净化禁忌刻痕。
    Cleanse {
        /// 祛魔台方块坐标。
        basin_pos: [Coord; 3],
        /// 装备槽位。
        slot: u16,
        /// 词条稳定 ID。
        entry_id: String,
    },
    /// 祛魔解刻台抽印成卷。
    Extract {
        /// 祛魔台方块坐标。
        basin_pos: [Coord; 3],
        /// 源装备槽位。
        src_slot: u16,
        /// 词条稳定 ID。
        entry_id: String,
    },
}

/// 铭刻候选池的种子：由世界种子单向导出，发给客户端预览用，反推不出地形种子。
pub(super) fn offer_seed(world_seed: u64) -> u64 {
    let mut input = b"mw-enchant-offers".to_vec();
    input.extend_from_slice(&world_seed.to_le_bytes());
    let digest = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, &input);
    let mut out = [0; 8];
    out.copy_from_slice(&digest.as_ref()[..8]);
    u64::from_le_bytes(out)
}

impl EnchantCmd {
    /// 客户端把共用编排操作换成联机命令；种子由服务端自己填。
    pub fn from_op(op: &EnchantOp) -> Self {
        match op.clone() {
            EnchantOp::Inscribe {
                table_pos,
                slot,
                route_index,
                ..
            } => Self::Inscribe {
                table_pos,
                slot,
                route_index,
            },
            EnchantOp::Retune { table_pos } => Self::Retune { table_pos },
            EnchantOp::Transfer {
                forge_pos,
                dst_slot,
                src_slot,
                entry_id,
            } => Self::Transfer {
                forge_pos,
                dst_slot,
                src_slot,
                entry_id,
            },
            EnchantOp::Upgrade {
                forge_pos,
                dst_slot,
                src_slot,
                entry_id,
            } => Self::Upgrade {
                forge_pos,
                dst_slot,
                src_slot,
                entry_id,
            },
            EnchantOp::Imprint {
                forge_pos,
                src_slot,
                entry_id,
            } => Self::Imprint {
                forge_pos,
                src_slot,
                entry_id,
            },
            EnchantOp::Cleanse {
                basin_pos,
                slot,
                entry_id,
            } => Self::Cleanse {
                basin_pos,
                slot,
                entry_id,
            },
            EnchantOp::Extract {
                basin_pos,
                src_slot,
                entry_id,
            } => Self::Extract {
                basin_pos,
                src_slot,
                entry_id,
            },
        }
    }

    /// 返回目标附魔设施方块坐标。
    pub fn station_pos(&self) -> [Coord; 3] {
        match *self {
            Self::Inscribe { table_pos, .. } | Self::Retune { table_pos } => table_pos,
            Self::Transfer { forge_pos, .. }
            | Self::Upgrade { forge_pos, .. }
            | Self::Imprint { forge_pos, .. } => forge_pos,
            Self::Cleanse { basin_pos, .. } | Self::Extract { basin_pos, .. } => basin_pos,
        }
    }

    /// 用服务端权威 `world_seed` 转换为共用编排操作。
    pub fn into_op(&self, world_seed: u64) -> EnchantOp {
        match self {
            Self::Inscribe {
                table_pos,
                slot,
                route_index,
            } => EnchantOp::Inscribe {
                table_pos: *table_pos,
                slot: *slot,
                route_index: *route_index,
                world_seed,
            },
            Self::Retune { table_pos } => EnchantOp::Retune {
                table_pos: *table_pos,
            },
            Self::Transfer {
                forge_pos,
                dst_slot,
                src_slot,
                entry_id,
            } => EnchantOp::Transfer {
                forge_pos: *forge_pos,
                dst_slot: *dst_slot,
                src_slot: *src_slot,
                entry_id: entry_id.clone(),
            },
            Self::Upgrade {
                forge_pos,
                dst_slot,
                src_slot,
                entry_id,
            } => EnchantOp::Upgrade {
                forge_pos: *forge_pos,
                dst_slot: *dst_slot,
                src_slot: *src_slot,
                entry_id: entry_id.clone(),
            },
            Self::Imprint {
                forge_pos,
                src_slot,
                entry_id,
            } => EnchantOp::Imprint {
                forge_pos: *forge_pos,
                src_slot: *src_slot,
                entry_id: entry_id.clone(),
            },
            Self::Cleanse {
                basin_pos,
                slot,
                entry_id,
            } => EnchantOp::Cleanse {
                basin_pos: *basin_pos,
                slot: *slot,
                entry_id: entry_id.clone(),
            },
            Self::Extract {
                basin_pos,
                src_slot,
                entry_id,
            } => EnchantOp::Extract {
                basin_pos: *basin_pos,
                src_slot: *src_slot,
                entry_id: entry_id.clone(),
            },
        }
    }
}

/// `/give` 带的铭刻数据：核对能用在这件物品上，返回物品键里的数据段。
pub(super) fn given(
    reg: &mw_items::ItemRegistry,
    item: &str,
    bytes: Option<&[u8]>,
) -> anyhow::Result<Vec<(String, Vec<u8>)>> {
    let Some(bytes) = bytes else {
        return Ok(Vec::new());
    };
    let id = reg
        .id(item)
        .ok_or_else(|| anyhow::anyhow!("unknown item"))?;
    let target = reg
        .enchant_target(id)
        .ok_or_else(|| anyhow::anyhow!("item cannot be enchanted"))?;
    mw_items::enchant::validate_state(target, &mw_items::enchant::decode_ench(bytes)?)?;
    Ok(vec![(
        mw_items::enchant::ENCH_DATA_KEY.to_owned(),
        bytes.to_vec(),
    )])
}
