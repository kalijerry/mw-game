//! 爆破提案必须先通过地形提交，才能触发物理复核。爆炸域不引用体素物理域。
use crate::Pos;
use mw_world::{BlockId, AIR};

/// 提交 [crate::Rules::wreck] 核实后的清空列表。只在整批成功时通知一次支撑复核，
/// 回调收到全部实际缺口（含伴随清空的门），由体素域统一裁去内部邻面。
/// 宿主可接 `PhysicsState::structural_removed` 或已有的 `flood_after_blast`，二选一。
///
/// # Errors
/// 地形提交出错时原样返回错误，不触发复核。
pub fn commit_removals<E>(
    removed: &[Pos],
    commit: impl FnOnce(&[(Pos, BlockId)]) -> Result<bool, E>,
    recheck: impl FnOnce(&[Pos]),
) -> Result<bool, E> {
    if removed.is_empty() {
        return Ok(false);
    }
    let edits: Vec<_> = removed.iter().map(|&p| (p, AIR)).collect();
    let committed = commit(&edits)?;
    if committed {
        recheck(removed);
    }
    Ok(committed)
}
