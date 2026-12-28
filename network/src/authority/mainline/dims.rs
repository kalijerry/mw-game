//! 双额外底座维度（`base:cinder_rift`、`base:void_sanctum`）挂载与防乒乓换维辅助。
//!
//! 完全独立于 `voyage::open_far`，不依赖任何可选玩法包。

use super::ledger;
use crate::authority::handoff::Ledger;
use crate::authority::handoff_hook::Part;
use crate::authority::service::AuthorityConfig;
use crate::authority::state::AuthorityState;
use crate::save_read::ConsistentSave;
use anyhow::{anyhow, bail, Result};
use mw_journal::Handoff;
use mw_mainline::{
    MainlineLedger, BLOCK_CINDER_PORTAL, BLOCK_RETURN_PORTAL, BLOCK_RIFT_STONE,
    BLOCK_SANCTUM_BRICK, BLOCK_SANCTUM_CRYSTAL, BLOCK_SANCTUM_PEDESTAL, BLOCK_SANCTUM_PORTAL,
    CINDER_RIFT_DIM, CINDER_RIFT_PRESET, OVERWORLD_DIM, VOID_SANCTUM_DIM, VOID_SANCTUM_PRESET,
};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::BlockRegistry;
use mw_worldgen::dimension::{DimensionDef, DimensionId};
use mw_worldgen::mainline::{CINDER_RIFT_SPAWN, VOID_SANCTUM_SPAWN};
use mw_worldgen::versioning::GeneratorPin;

/// 炽隙维度标识。
pub(in crate::authority) fn cinder_rift_id() -> Result<DimensionId> {
    DimensionId::parse(CINDER_RIFT_DIM).map_err(|e| anyhow!(e))
}

/// 终境虚空圣所维度标识。
pub(in crate::authority) fn void_sanctum_id() -> Result<DimensionId> {
    DimensionId::parse(VOID_SANCTUM_DIM).map_err(|e| anyhow!(e))
}

/// 归途/主世界维度标识。
pub(in crate::authority) fn overworld_id() -> Result<DimensionId> {
    DimensionId::parse(OVERWORLD_DIM).map_err(|e| anyhow!(e))
}

/// 分代存档且启用区域授权时，若方块表含底座主线方块则挂载双额外底座维度。
///
/// 不依赖 `mw-voyage`、`mw-combat`、`mw-machine` 等任何可选玩法包。
pub(in crate::authority) fn open_base_dims(save: &mut ConsistentSave, cfg: &AuthorityConfig) {
    let generational = crate::save_read::is_generational(&cfg.save_dir).unwrap_or(false);
    if !cfg.grants.regional() || !generational {
        return;
    }
    let has = |n: &str| save.blocks.lookup(n).is_some();
    let cinder_ready = [BLOCK_RIFT_STONE, BLOCK_CINDER_PORTAL].into_iter().all(has);
    let sanctum_ready = [
        BLOCK_SANCTUM_BRICK,
        BLOCK_SANCTUM_PEDESTAL,
        BLOCK_SANCTUM_PORTAL,
        BLOCK_SANCTUM_CRYSTAL,
        BLOCK_RETURN_PORTAL,
    ]
    .into_iter()
    .all(has);

    let cinder = cinder_ready
        .then(|| {
            Some(DimensionDef {
                id: cinder_rift_id().ok()?,
                pin: GeneratorPin {
                    preset: CINDER_RIFT_PRESET.into(),
                    ..GeneratorPin::default()
                },
                spawn: Some(CINDER_RIFT_SPAWN),
            })
        })
        .flatten();
    let sanctum = sanctum_ready
        .then(|| {
            Some(DimensionDef {
                id: void_sanctum_id().ok()?,
                pin: GeneratorPin {
                    preset: VOID_SANCTUM_PRESET.into(),
                    ..GeneratorPin::default()
                },
                spawn: Some(VOID_SANCTUM_SPAWN),
            })
        })
        .flatten();

    for def in cinder.into_iter().chain(sanctum) {
        if save.dimensions.iter().all(|d| d.id != def.id) {
            save.dimensions.push(def);
        }
    }
}

/// 原子切换玩家维度，可同步提交主线账本变更、更新离开记录并施加传送冷却。
pub(super) struct DimTransfer<'a> {
    /// 发起操作元数据。
    pub(super) who: (PlayerId, OpId, u64, Digest),
    /// 日志账本类型（右键命令用 `Command`，踩入传送门用 `Server`）。
    pub(super) ledger_kind: Ledger,
    /// 回执字节（踩入传送门传空切片）。
    pub(super) receipt: &'a [u8],
    /// 目标维度。
    pub(super) target: DimensionId,
    /// 是否将当前脚位记入离开维度记忆。
    pub(super) leave: Option<[f64; 3]>,
    /// 目标维度显式落点（例如归途星门返回出生点或个人重生点）。
    pub(super) landing_override: Option<[f64; 3]>,
    /// 若本次换维同时更新主线账本，携带新账本一同落日志。
    pub(super) mainline_next: Option<MainlineLedger>,
    /// 本次换维完成后的世界游戏毫秒，用于写入防乒乓冷却。
    pub(super) now_ms: u64,
}

/// 执行带交接日志与 `DimGate` 代次递增的维度切换。
pub(super) fn switch_player_dim(st: &mut AuthorityState, req: DimTransfer<'_>) -> Result<()> {
    let (player, op, now, _) = req.who;
    if !st.route.dims.is_mounted(&req.target) {
        bail!("dimension not mounted: {}", req.target.as_str());
    }
    let pre_player = st.players.stable_rev(player);
    let mut parts = vec![Part {
        name: crate::authority::dim_switch::DIM_DOMAIN.to_owned(),
        pre: pre_player,
        post: pre_player + 1,
        stage: encode_dim_stage(req.target.as_str(), req.leave),
    }];
    let mainline_part = match req.mainline_next.as_ref() {
        Some(next) => Some(st.story.mainline.part(next)?),
        None => None,
    };
    if let Some(part) = mainline_part {
        parts.push(part);
    }
    let logged = st.log_parts(req.ledger_kind, req.who, Handoff::None, parts, req.receipt)?;
    if let Err(e) = st.route.dims.switch(player, req.target.clone()) {
        st.void_logged(logged, player, op, now);
        bail!("dimension switch failed: {e}");
    }
    if let Some(next) = req.mainline_next {
        ledger::apply(&mut st.story.mainline, next);
    }
    st.ensure_factory_in(&req.target)?;
    if let Some(feet) = req.landing_override {
        st.players
            .remember_without_rev(player, req.target.as_str(), feet);
    }
    st.players
        .change_dimension(player, req.target.as_str(), req.leave);
    st.leave(player);
    let landing = req
        .landing_override
        .or_else(|| st.players.remembered(player, req.target.as_str()))
        .or_else(|| {
            let spawn = st.route.dim_spawns.get(&req.target)?;
            Some([0, 1, 2].map(|k| spawn[k] as f64 + if k == 1 { 1.0 } else { 0.5 }))
        });
    if let Some(feet) = landing {
        st.grants.track_position(player, feet);
        let _ = st.in_dim(&req.target, |st| {
            st.reconcile_residency();
        });
    }
    st.story.mainline.set_portal_cooldown(player, req.now_ms);
    Ok(())
}

/// 编码版本 2 换维载荷，与 `authority::dim_switch::parse_dim_stage` 完全兼容。
fn encode_dim_stage(dim: &str, leave: Option<[f64; 3]>) -> Vec<u8> {
    let mut out = vec![1, u8::from(leave.is_some())];
    for v in leave.into_iter().flatten() {
        out.extend(v.to_bits().to_le_bytes());
    }
    out.extend_from_slice(dim.as_bytes());
    out
}
